// SPDX-License-Identifier: GPL-3.0-only
// Gives a LibreCalc calculator Wi-Fi over USB. The ESP32-S3's native USB port is the host and
// the calculator is the device: its one vendor bulk channel (EP 0x01 out, 0x81 in) carries
// requests from the calculator and the replies to them, one at a time. See README.md.

#include <errno.h>
#include <string.h>

#include "esp_crt_bundle.h"
#include "esp_event.h"
#include "esp_log.h"
#include "esp_rom_crc.h"
#include "esp_netif.h"
#include "esp_tls.h"
#include "esp_wifi.h"
#include "freertos/FreeRTOS.h"
#include "freertos/semphr.h"
#include "freertos/stream_buffer.h"
#include "freertos/task.h"
#include "lwip/netdb.h"
#include "lwip/sockets.h"
#include "nvs_flash.h"
#include "usb/usb_host.h"

static const char *TAG = "lcnet";

#define VENDOR_ID 0x0483
#define PRODUCT_ID 0xA291
#define ENDPOINT_IN 0x81
#define ENDPOINT_OUT 0x01
// One packet: the calculator never ends a write with a short packet, so a longer IN transfer could
// keep the end of a request waiting for bytes that never come.
#define IN_SIZE 64

#define VERSION 1
#define MAGIC "LCNT"
#define REQUEST_HEADER 10
#define REPLY_HEADER 9
#define MAX_DATA 4096
// Every reply ends with the CRC-32 of its status, length and payload.
#define REPLY_CRC 4
// A request that stops arriving for this long is dropped, so the next one is read on its own.
#define STALE_MS 2000
#define CONNECT_TIMEOUT_MS 10000
#define SEND_TIMEOUT_MS 5000
#define SOCKETS 8
#define SCAN_RESULTS 20

enum command {
    INFO = 0x01,
    SCAN = 0x02,
    JOIN = 0x03,
    LEAVE = 0x04,
    RESEND = 0x05,
    RESOLVE = 0x10,
    OPEN = 0x11,
    SEND = 0x12,
    RECEIVE = 0x13,
    CLOSE = 0x14,
};

enum status {
    STATUS_OK = 0,
    STATUS_BAD_REQUEST = 1,
    STATUS_NO_WIFI = 2,
    STATUS_NOT_FOUND = 3,
    STATUS_FAILED = 4,
    STATUS_BAD_HANDLE = 5,
    STATUS_CLOSED = 6,
    STATUS_TOO_LARGE = 7,
};

enum wifi_state { IDLE = 0, CONNECTING = 1, CONNECTED = 2 };

// ---- USB host ----

static usb_host_client_handle_t client;
static StreamBufferHandle_t received;
static SemaphoreHandle_t usb_lock;
static SemaphoreHandle_t sent;

// Guarded by usb_lock.
static usb_device_handle_t device;
static bool gone;
static bool in_busy;
static bool out_busy;
static bool out_ok;
static usb_transfer_t *in_transfer;
static usb_transfer_t *out_transfer;
static uint8_t new_address;

// Each connection and disconnection starts a session. IN transfers only start once the protocol
// task has caught up with the session, so no bytes from an earlier one reach a new one.
static volatile uint32_t session;
static volatile uint32_t acknowledged;

static void in_done(usb_transfer_t *transfer)
{
    if (transfer->status == USB_TRANSFER_STATUS_COMPLETED && transfer->actual_num_bytes > 0) {
        xStreamBufferSend(received, transfer->data_buffer, transfer->actual_num_bytes, 0);
    }
    xSemaphoreTake(usb_lock, portMAX_DELAY);
    in_busy = false;
    xSemaphoreGive(usb_lock);
}

static void out_done(usb_transfer_t *transfer)
{
    xSemaphoreTake(usb_lock, portMAX_DELAY);
    out_busy = false;
    out_ok = transfer->status == USB_TRANSFER_STATUS_COMPLETED &&
             transfer->actual_num_bytes == transfer->num_bytes;
    xSemaphoreGive(usb_lock);
    xSemaphoreGive(sent);
}

static void client_event(const usb_host_client_event_msg_t *message, void *argument)
{
    if (message->event == USB_HOST_CLIENT_EVENT_NEW_DEV) {
        new_address = message->new_dev.address;
    } else if (message->event == USB_HOST_CLIENT_EVENT_DEV_GONE) {
        xSemaphoreTake(usb_lock, portMAX_DELAY);
        bool ours = device == message->dev_gone.dev_hdl;
        if (ours) {
            gone = true;
            session++;
        }
        xSemaphoreGive(usb_lock);
        if (ours) {
            // Ends the transfers in flight; close_device() finishes once their callbacks ran.
            usb_host_endpoint_halt(device, ENDPOINT_IN);
            usb_host_endpoint_flush(device, ENDPOINT_IN);
            usb_host_endpoint_halt(device, ENDPOINT_OUT);
            usb_host_endpoint_flush(device, ENDPOINT_OUT);
        }
    }
}

static void open_device(uint8_t address)
{
    usb_device_handle_t handle;
    if (usb_host_device_open(client, address, &handle) != ESP_OK) {
        return;
    }
    const usb_device_desc_t *descriptor;
    if (usb_host_get_device_descriptor(handle, &descriptor) != ESP_OK ||
        descriptor->idVendor != VENDOR_ID || descriptor->idProduct != PRODUCT_ID ||
        usb_host_interface_claim(client, handle, 0, 0) != ESP_OK) {
        ESP_LOGW(TAG, "ignoring a device that is not a LibreCalc calculator");
        usb_host_device_close(client, handle);
        return;
    }
    in_transfer->device_handle = handle;
    out_transfer->device_handle = handle;
    xSemaphoreTake(usb_lock, portMAX_DELAY);
    device = handle;
    gone = false;
    session++;
    xSemaphoreGive(usb_lock);
    ESP_LOGI(TAG, "calculator connected");
}

// Closes the device once a disconnection has finished every transfer in flight.
static void close_device(void)
{
    xSemaphoreTake(usb_lock, portMAX_DELAY);
    usb_device_handle_t handle = gone && !in_busy && !out_busy ? device : NULL;
    if (handle) {
        device = NULL;
    }
    xSemaphoreGive(usb_lock);
    if (handle) {
        usb_host_interface_release(client, handle, 0);
        usb_host_device_close(client, handle);
        ESP_LOGI(TAG, "calculator disconnected");
    }
}

static void start_receiving(void)
{
    xSemaphoreTake(usb_lock, portMAX_DELAY);
    if (device && !gone && !in_busy && acknowledged == session &&
        xStreamBufferSpacesAvailable(received) >= IN_SIZE) {
        in_transfer->num_bytes = IN_SIZE;
        in_busy = usb_host_transfer_submit(in_transfer) == ESP_OK;
    }
    xSemaphoreGive(usb_lock);
}

static void usb_library_task(void *argument)
{
    for (;;) {
        uint32_t flags;
        usb_host_lib_handle_events(portMAX_DELAY, &flags);
        if (flags & USB_HOST_LIB_EVENT_FLAGS_NO_CLIENTS) {
            usb_host_device_free_all();
        }
    }
}

static void usb_client_task(void *argument)
{
    for (;;) {
        usb_host_client_handle_events(client, pdMS_TO_TICKS(5));
        if (new_address) {
            uint8_t address = new_address;
            new_address = 0;
            if (!device) {
                open_device(address);
            }
        }
        close_device();
        start_receiving();
    }
}

static void usb_start(void)
{
    received = xStreamBufferCreate(8192, 1);
    usb_lock = xSemaphoreCreateMutex();
    sent = xSemaphoreCreateBinary();
    const usb_host_config_t host = {.intr_flags = ESP_INTR_FLAG_LEVEL1};
    ESP_ERROR_CHECK(usb_host_install(&host));
    xTaskCreate(usb_library_task, "usb_library", 4096, NULL, 6, NULL);
    const usb_host_client_config_t config = {
        .is_synchronous = false,
        .max_num_event_msg = 5,
        .async = {.client_event_callback = client_event},
    };
    ESP_ERROR_CHECK(usb_host_client_register(&config, &client));
    ESP_ERROR_CHECK(usb_host_transfer_alloc(IN_SIZE, 0, &in_transfer));
    ESP_ERROR_CHECK(
        usb_host_transfer_alloc(REPLY_HEADER + MAX_DATA + REPLY_CRC, 0, &out_transfer));
    in_transfer->bEndpointAddress = ENDPOINT_IN;
    in_transfer->callback = in_done;
    out_transfer->bEndpointAddress = ENDPOINT_OUT;
    out_transfer->callback = out_done;
    xTaskCreate(usb_client_task, "usb_client", 4096, NULL, 5, NULL);
}

static bool usb_send(const uint8_t *data, size_t length)
{
    xSemaphoreTake(usb_lock, portMAX_DELAY);
    bool started = device && !gone && acknowledged == session;
    if (started) {
        memcpy(out_transfer->data_buffer, data, length);
        out_transfer->num_bytes = length;
        started = out_busy = usb_host_transfer_submit(out_transfer) == ESP_OK;
    }
    xSemaphoreGive(usb_lock);
    // The calculator holds replies off while its app is busy, so this waits as long as it takes:
    // a disconnection ends the transfer.
    return started && xSemaphoreTake(sent, portMAX_DELAY) == pdTRUE && out_ok;
}

// ---- Wi-Fi ----

static volatile enum wifi_state wifi_state = IDLE;
static volatile bool wanted;
static esp_ip4_addr_t address;

static void wifi_event(void *argument, esp_event_base_t base, int32_t id, void *data)
{
    if (base == WIFI_EVENT && id == WIFI_EVENT_STA_DISCONNECTED) {
        address.addr = 0;
        wifi_state = wanted ? CONNECTING : IDLE;
        if (wanted) {
            esp_wifi_connect();
        }
    } else if (base == IP_EVENT && id == IP_EVENT_STA_GOT_IP) {
        address = ((ip_event_got_ip_t *)data)->ip_info.ip;
        wifi_state = CONNECTED;
        ESP_LOGI(TAG, "got " IPSTR, IP2STR(&address));
    }
}

static void wifi_start(void)
{
    esp_err_t error = nvs_flash_init();
    if (error == ESP_ERR_NVS_NO_FREE_PAGES || error == ESP_ERR_NVS_NEW_VERSION_FOUND) {
        ESP_ERROR_CHECK(nvs_flash_erase());
        error = nvs_flash_init();
    }
    ESP_ERROR_CHECK(error);
    ESP_ERROR_CHECK(esp_netif_init());
    ESP_ERROR_CHECK(esp_event_loop_create_default());
    esp_netif_create_default_wifi_sta();
    const wifi_init_config_t init = WIFI_INIT_CONFIG_DEFAULT();
    ESP_ERROR_CHECK(esp_wifi_init(&init));
    ESP_ERROR_CHECK(esp_event_handler_register(WIFI_EVENT, ESP_EVENT_ANY_ID, wifi_event, NULL));
    ESP_ERROR_CHECK(esp_event_handler_register(IP_EVENT, IP_EVENT_STA_GOT_IP, wifi_event, NULL));
    ESP_ERROR_CHECK(esp_wifi_set_mode(WIFI_MODE_STA));
    ESP_ERROR_CHECK(esp_wifi_start());
    // The last network joined is kept in flash and joined again.
    wifi_config_t config;
    if (esp_wifi_get_config(WIFI_IF_STA, &config) == ESP_OK && config.sta.ssid[0]) {
        wanted = true;
        wifi_state = CONNECTING;
        esp_wifi_connect();
    }
}

// ---- Requests ----

struct socket {
    esp_tls_t *tls;
    bool secure;
};

static struct socket sockets[SOCKETS];
static uint8_t reply[REPLY_HEADER + MAX_DATA + REPLY_CRC];
static uint8_t *const payload = reply + REPLY_HEADER;
// The last reply's size, to send it again when it arrived damaged.
static size_t reply_size;

static void close_sockets(void)
{
    for (int handle = 0; handle < SOCKETS; handle++) {
        if (sockets[handle].tls) {
            esp_tls_conn_destroy(sockets[handle].tls);
            sockets[handle].tls = NULL;
        }
    }
}

// Whether a non-blocking read or write did nothing for now rather than fail.
static bool would_block(const struct socket *socket, ssize_t result)
{
    if (socket->secure) {
        return result == ESP_TLS_ERR_SSL_WANT_READ || result == ESP_TLS_ERR_SSL_WANT_WRITE;
    }
    return result < 0 && (errno == EAGAIN || errno == EWOULDBLOCK);
}

static struct socket *find_socket(uint8_t handle)
{
    return handle < SOCKETS && sockets[handle].tls ? &sockets[handle] : NULL;
}

// Copies `data` (up to `length` bytes, no NUL) into a NUL-terminated `string` of `size` bytes.
static bool take_string(char *string, size_t size, const uint8_t *data, size_t length)
{
    if (length == 0 || length >= size || memchr(data, 0, length)) {
        return false;
    }
    memcpy(string, data, length);
    string[length] = 0;
    return true;
}

static uint8_t info(size_t *length)
{
    wifi_ap_record_t ap = {0};
    bool connected = wifi_state == CONNECTED && esp_wifi_sta_get_ap_info(&ap) == ESP_OK;
    payload[0] = VERSION;
    payload[1] = wifi_state;
    memcpy(&payload[2], &address.addr, 4);
    payload[6] = connected ? (uint8_t)ap.rssi : 0;
    size_t ssid = connected ? strnlen((const char *)ap.ssid, sizeof(ap.ssid)) : 0;
    memcpy(&payload[7], ap.ssid, ssid);
    *length = 7 + ssid;
    return STATUS_OK;
}

static uint8_t scan(size_t *length)
{
    if (esp_wifi_scan_start(NULL, true) != ESP_OK) {
        return STATUS_FAILED;
    }
    uint16_t count = SCAN_RESULTS;
    static wifi_ap_record_t records[SCAN_RESULTS];
    if (esp_wifi_scan_get_ap_records(&count, records) != ESP_OK) {
        return STATUS_FAILED;
    }
    size_t end = 0;
    for (int index = 0; index < count; index++) {
        size_t ssid = strnlen((const char *)records[index].ssid, sizeof(records[index].ssid));
        payload[end++] = (uint8_t)records[index].rssi;
        payload[end++] = records[index].authmode != WIFI_AUTH_OPEN;
        payload[end++] = ssid;
        memcpy(&payload[end], records[index].ssid, ssid);
        end += ssid;
    }
    *length = end;
    return STATUS_OK;
}

static uint8_t join(const uint8_t *data, size_t length)
{
    const uint8_t *separator = memchr(data, 0, length);
    wifi_config_t config = {0};
    if (!separator) {
        return STATUS_BAD_REQUEST;
    }
    size_t ssid = separator - data;
    size_t password = length - ssid - 1;
    if (ssid == 0 || ssid > sizeof(config.sta.ssid) || password >= sizeof(config.sta.password)) {
        return STATUS_BAD_REQUEST;
    }
    memcpy(config.sta.ssid, data, ssid);
    memcpy(config.sta.password, separator + 1, password);
    wanted = false;
    esp_wifi_disconnect();
    if (esp_wifi_set_config(WIFI_IF_STA, &config) != ESP_OK) {
        return STATUS_FAILED;
    }
    wanted = true;
    wifi_state = CONNECTING;
    return esp_wifi_connect() == ESP_OK ? STATUS_OK : STATUS_FAILED;
}

static uint8_t leave(void)
{
    wifi_config_t config = {0};
    wanted = false;
    esp_wifi_disconnect();
    esp_wifi_set_config(WIFI_IF_STA, &config);
    wifi_state = IDLE;
    return STATUS_OK;
}

static uint8_t resolve(const uint8_t *data, size_t length, size_t *reply_length)
{
    char host[256];
    if (!take_string(host, sizeof(host), data, length)) {
        return STATUS_BAD_REQUEST;
    }
    if (wifi_state != CONNECTED) {
        return STATUS_NO_WIFI;
    }
    const struct addrinfo hints = {.ai_family = AF_INET, .ai_socktype = SOCK_STREAM};
    struct addrinfo *result;
    if (getaddrinfo(host, NULL, &hints, &result) != 0 || !result) {
        return STATUS_NOT_FOUND;
    }
    memcpy(payload, &((struct sockaddr_in *)result->ai_addr)->sin_addr.s_addr, 4);
    freeaddrinfo(result);
    *reply_length = 4;
    return STATUS_OK;
}

static uint8_t open_socket(const uint8_t *data, size_t length, size_t *reply_length)
{
    char host[256];
    if (length < 4 || data[0] > 1 || !take_string(host, sizeof(host), data + 3, length - 3)) {
        return STATUS_BAD_REQUEST;
    }
    if (wifi_state != CONNECTED) {
        return STATUS_NO_WIFI;
    }
    int handle = 0;
    while (handle < SOCKETS && sockets[handle].tls) {
        handle++;
    }
    if (handle == SOCKETS) {
        return STATUS_BAD_HANDLE;
    }
    bool secure = data[0] == 1;
    int port = data[1] | data[2] << 8;
    esp_tls_cfg_t config = {
        .timeout_ms = CONNECT_TIMEOUT_MS,
        .crt_bundle_attach = secure ? esp_crt_bundle_attach : NULL,
        .is_plain_tcp = !secure,
    };
    esp_tls_t *tls = esp_tls_init();
    if (!tls) {
        return STATUS_FAILED;
    }
    if (esp_tls_conn_new_sync(host, strlen(host), port, &config, tls) != 1) {
        esp_tls_conn_destroy(tls);
        return STATUS_FAILED;
    }
    // Reads return at once with whatever has arrived, so the calculator can poll them.
    int fd;
    esp_tls_get_conn_sockfd(tls, &fd);
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
    sockets[handle] = (struct socket){.tls = tls, .secure = secure};
    payload[0] = handle;
    *reply_length = 1;
    return STATUS_OK;
}

static uint8_t send_data(uint8_t handle, const uint8_t *data, size_t length)
{
    struct socket *socket = find_socket(handle);
    if (!socket) {
        return STATUS_BAD_HANDLE;
    }
    TickType_t end = xTaskGetTickCount() + pdMS_TO_TICKS(SEND_TIMEOUT_MS);
    size_t written = 0;
    while (written < length) {
        ssize_t result = esp_tls_conn_write(socket->tls, data + written, length - written);
        if (result > 0) {
            written += result;
        } else if (!would_block(socket, result)) {
            return STATUS_CLOSED;
        } else if (xTaskGetTickCount() >= end) {
            return STATUS_FAILED;
        } else {
            vTaskDelay(1);
        }
    }
    return STATUS_OK;
}

static uint8_t receive_data(uint8_t handle, const uint8_t *data, size_t length,
                            size_t *reply_length)
{
    struct socket *socket = find_socket(handle);
    if (!socket) {
        return STATUS_BAD_HANDLE;
    }
    if (length != 2) {
        return STATUS_BAD_REQUEST;
    }
    size_t most = data[0] | data[1] << 8;
    most = most < MAX_DATA ? most : MAX_DATA;
    if (most == 0) {
        return STATUS_OK;
    }
    ssize_t result = esp_tls_conn_read(socket->tls, payload, most);
    if (result > 0) {
        *reply_length = result;
        return STATUS_OK;
    }
    return would_block(socket, result) ? STATUS_OK : STATUS_CLOSED;
}

static uint8_t close_socket(uint8_t handle)
{
    struct socket *socket = find_socket(handle);
    if (!socket) {
        return STATUS_BAD_HANDLE;
    }
    esp_tls_conn_destroy(socket->tls);
    socket->tls = NULL;
    return STATUS_OK;
}

static uint8_t handle_request(uint8_t command, uint8_t handle, const uint8_t *data, size_t length,
                              size_t *reply_length)
{
    switch (command) {
    case INFO:
        return info(reply_length);
    case SCAN:
        return scan(reply_length);
    case JOIN:
        return join(data, length);
    case LEAVE:
        return leave();
    case RESOLVE:
        return resolve(data, length, reply_length);
    case OPEN:
        return open_socket(data, length, reply_length);
    case SEND:
        return send_data(handle, data, length);
    case RECEIVE:
        return receive_data(handle, data, length, reply_length);
    case CLOSE:
        return close_socket(handle);
    default:
        return STATUS_BAD_REQUEST;
    }
}

static void answer(uint8_t status, size_t length)
{
    memcpy(reply, MAGIC, 4);
    reply[4] = status;
    for (int index = 0; index < 4; index++) {
        reply[5 + index] = length >> (8 * index);
    }
    uint32_t crc = esp_rom_crc32_le(0, reply + 4, REPLY_HEADER - 4 + length);
    for (int index = 0; index < 4; index++) {
        reply[REPLY_HEADER + length + index] = crc >> (8 * index);
    }
    reply_size = REPLY_HEADER + length + REPLY_CRC;
    usb_send(reply, reply_size);
}

static void protocol_task(void *argument)
{
    static uint8_t request[REQUEST_HEADER + MAX_DATA];
    size_t filled = 0;
    // The bytes still to come of a request too large to read, which are thrown away.
    size_t skip = 0;
    TickType_t heard = 0;
    for (;;) {
        if (acknowledged != session) {
            // A new calculator, or a new app on it: nothing from before carries over.
            close_sockets();
            uint8_t junk[64];
            while (xStreamBufferReceive(received, junk, sizeof(junk), 0) > 0) {
            }
            filled = 0;
            skip = 0;
            acknowledged = session;
        }
        size_t room = sizeof(request) - filled;
        size_t read = room ? xStreamBufferReceive(received, request + filled, room,
                                                  pdMS_TO_TICKS(100))
                           : 0;
        TickType_t now = xTaskGetTickCount();
        if (read > 0) {
            heard = now;
        } else if (now - heard >= pdMS_TO_TICKS(STALE_MS)) {
            filled = 0;
            skip = 0;
        }
        filled += read;
        size_t skipped = skip < filled ? skip : filled;
        memmove(request, request + skipped, filled - skipped);
        filled -= skipped;
        skip -= skipped;
        // Start at the magic: anything before it is left over from a request cut short.
        size_t start = 0;
        while (start + 4 <= filled && memcmp(request + start, MAGIC, 4) != 0) {
            start++;
        }
        if (start + 4 > filled) {
            start = filled > 3 ? filled - 3 : 0;
        }
        memmove(request, request + start, filled - start);
        filled -= start;
        if (filled < REQUEST_HEADER) {
            continue;
        }
        uint32_t length = request[6] | request[7] << 8 | request[8] << 16 | (uint32_t)request[9] << 24;
        if (length > MAX_DATA) {
            skip = REQUEST_HEADER + length;
            skipped = skip < filled ? skip : filled;
            memmove(request, request + skipped, filled - skipped);
            filled -= skipped;
            skip -= skipped;
            answer(STATUS_TOO_LARGE, 0);
            continue;
        }
        if (filled < REQUEST_HEADER + length) {
            continue;
        }
        uint8_t command = request[4];
        size_t reply_length = 0;
        uint8_t status = command == RESEND ? STATUS_OK
                                           : handle_request(command, request[5],
                                                            request + REQUEST_HEADER, length,
                                                            &reply_length);
        size_t used = REQUEST_HEADER + length;
        memmove(request, request + used, filled - used);
        filled -= used;
        if (command == RESEND) {
            usb_send(reply, reply_size);
        } else {
            answer(status, reply_length);
        }
    }
}

void app_main(void)
{
    wifi_start();
    usb_start();
    xTaskCreate(protocol_task, "protocol", 8192, NULL, 4, NULL);
}
