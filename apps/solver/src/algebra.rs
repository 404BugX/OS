// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String, vec, vec::Vec};
use core::ops::{Add, Div, Mul, Neg, Sub};
use librecalc_numeric::{format, solve};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const fn new(re: f64, im: f64) -> Self {
        Complex { re, im }
    }

    pub fn abs(self) -> f64 {
        libm::hypot(self.re, self.im)
    }

    fn conj(self) -> Self {
        Complex::new(self.re, -self.im)
    }
}

impl Add for Complex {
    type Output = Complex;
    fn add(self, o: Complex) -> Complex {
        Complex::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Complex {
    type Output = Complex;
    fn sub(self, o: Complex) -> Complex {
        Complex::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Complex {
    type Output = Complex;
    fn mul(self, o: Complex) -> Complex {
        Complex::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

impl Div for Complex {
    type Output = Complex;
    fn div(self, o: Complex) -> Complex {
        let d = o.re * o.re + o.im * o.im;
        Complex::new(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }
}

impl Neg for Complex {
    type Output = Complex;
    fn neg(self) -> Complex {
        Complex::new(-self.re, -self.im)
    }
}

pub fn complex_text(z: Complex, digits: usize) -> String {
    let size = libm::fabs(z.im);
    let im = if size == 1.0 {
        String::new()
    } else {
        format(size, digits)
    };
    match (z.re == 0.0, z.im == 0.0) {
        (_, true) => format(z.re, digits),
        (true, false) => format!("{}{im}i", if z.im < 0.0 { "-" } else { "" }),
        (false, false) => {
            let sign = if z.im < 0.0 { '-' } else { '+' };
            format!("{}{sign}{im}i", format(z.re, digits))
        }
    }
}

/// `x` rounded to an integer when it is one up to rounding errors (but not to 0: a tiny `x` may
/// be right).
pub fn snap(x: f64) -> f64 {
    let n = libm::round(x);
    if n != 0.0 && libm::fabs(x - n) <= 1e-9 * libm::fabs(x) {
        n + 0.0
    } else {
        x
    }
}

fn eval(c: &[f64], z: Complex) -> Complex {
    c.iter().rev().fold(Complex::new(0.0, 0.0), |sum, &k| {
        sum * z + Complex::new(k, 0.0)
    })
}

fn derive(c: &[f64]) -> Vec<f64> {
    c.iter()
        .enumerate()
        .skip(1)
        .map(|(k, &v)| v * k as f64)
        .collect()
}

fn polish(c: &[f64], d: &[f64], mut z: Complex) -> Complex {
    let mut value = eval(c, z).abs();
    for _ in 0..20 {
        let slope = eval(d, z);
        if value == 0.0 || slope.abs() == 0.0 {
            break;
        }
        let next = z - eval(c, z) / slope;
        let next_value = eval(c, next).abs();
        if !(next_value < value) {
            break;
        }
        (z, value) = (next, next_value);
    }
    z
}

/// Every root of the polynomial with these coefficients (constant first, the last one not 0),
/// with its multiplicity: real ones first, ascending, then conjugate pairs, `+` first.
/// Tiny imaginary parts and near-integers are rounded away.
pub fn polynomial_roots(c: &[f64]) -> Vec<(Complex, usize)> {
    let n = c.len().saturating_sub(1);
    let d = derive(c);
    let found: Vec<Complex> = match n {
        0 => Vec::new(),
        1 => vec![Complex::new(-c[0] / c[1], 0.0)],
        2 => quadratic(c[2], c[1], c[0]).to_vec(),
        _ => durand_kerner(c),
    };
    // Exact from the real side: a real root found by sign changes, Newton-refined, beats the
    // complex iteration (which only gets multiple roots to √ε or ∛ε).
    let real: Vec<f64> = solve::polynomial_roots(c)
        .into_iter()
        .map(|x| polish(c, &d, Complex::new(x, 0.0)).re)
        .collect();
    let scale = found.iter().fold(1.0f64, |m, z| m.max(z.abs()));
    // A multiple root comes out as a small cluster, whose centre is accurate: (sum, count).
    let mut clusters: Vec<(Complex, usize)> = Vec::new();
    for z in found {
        let near = real
            .iter()
            .copied()
            .min_by(|a, b| libm::hypot(z.re - a, z.im).total_cmp(&libm::hypot(z.re - b, z.im)));
        let z = match near {
            Some(r) if libm::hypot(z.re - r, z.im) <= 1e-4 * libm::fabs(r).max(1.0) => {
                Complex::new(r, 0.0)
            }
            _ => z,
        };
        let close = |(sum, count): &&mut (Complex, usize)| {
            let centre = *sum / Complex::new(*count as f64, 0.0);
            (centre - z).abs() <= 1e-5 * centre.abs().max(1.0)
        };
        match clusters.iter_mut().find(close) {
            Some((sum, count)) => (*sum, *count) = (*sum + z, *count + 1),
            None => clusters.push((z, 1)),
        }
    }
    let tiny = |x: f64| libm::fabs(x) <= 1e-12 * scale;
    let mut roots: Vec<(Complex, usize)> = clusters
        .into_iter()
        .map(|(sum, count)| {
            // A root of multiplicity m is a simple root of the (m−1)th derivative.
            let mut q = c.to_vec();
            for _ in 1..count {
                q = derive(&q);
            }
            let z = polish(&q, &derive(&q), sum / Complex::new(count as f64, 0.0));
            let z = if libm::fabs(z.im) <= 1e-10 * scale {
                Complex::new(polish(c, &d, Complex::new(z.re, 0.0)).re, 0.0)
            } else {
                z
            };
            let part = |x: f64| if tiny(x) { 0.0 } else { snap(x) };
            (Complex::new(part(z.re), part(z.im)), count)
        })
        .collect();
    roots.sort_by(|(a, _), (b, _)| {
        (a.im != 0.0)
            .cmp(&(b.im != 0.0))
            .then(a.re.total_cmp(&b.re))
            .then(b.im.total_cmp(&a.im))
    });
    // Conjugates exactly: each one below the axis mirrors the one above it.
    let upper: Vec<(Complex, usize)> = roots.iter().copied().filter(|(z, _)| z.im > 0.0).collect();
    if upper.len() == roots.iter().filter(|(z, _)| z.im < 0.0).count() {
        roots.retain(|(z, _)| z.im == 0.0);
        for (z, count) in upper {
            roots.extend([(z, count), (z.conj(), count)]);
        }
    }
    roots
}

fn quadratic(a: f64, b: f64, k: f64) -> [Complex; 2] {
    let delta = b * b - 4.0 * a * k;
    if delta >= 0.0 {
        let q = -0.5 * (b + libm::copysign(libm::sqrt(delta), b));
        let (x1, x2) = if q == 0.0 { (0.0, 0.0) } else { (q / a, k / q) };
        [Complex::new(x1.min(x2), 0.0), Complex::new(x1.max(x2), 0.0)]
    } else {
        let re = -b / (2.0 * a);
        let im = libm::sqrt(-delta) / (2.0 * libm::fabs(a));
        [Complex::new(re, im), Complex::new(re, -im)]
    }
}

fn durand_kerner(c: &[f64]) -> Vec<Complex> {
    let n = c.len() - 1;
    let lead = c[n];
    let monic: Vec<f64> = c.iter().map(|&k| k / lead).collect();
    let radius = 1.0 + monic[..n].iter().fold(0.0f64, |m, &k| m.max(libm::fabs(k)));
    // Starting points spread on a spiral, none of them real or symmetric.
    let seed = Complex::new(0.4, 0.9);
    let mut z: Vec<Complex> = Vec::with_capacity(n);
    let mut power = Complex::new(1.0, 0.0);
    for _ in 0..n {
        z.push(power * Complex::new(radius.min(10.0), 0.0));
        power = power * seed;
    }
    for _ in 0..500 {
        let mut moved = 0.0f64;
        for i in 0..n {
            let mut denominator = Complex::new(1.0, 0.0);
            for j in 0..n {
                if i != j {
                    denominator = denominator * (z[i] - z[j]);
                }
            }
            if denominator.abs() == 0.0 {
                denominator = Complex::new(1e-12, 0.0);
            }
            let step = eval(&monic, z[i]) / denominator;
            z[i] = z[i] - step;
            moved = moved.max(step.abs() / z[i].abs().max(1.0));
        }
        if moved <= 1e-15 {
            break;
        }
    }
    let d = derive(c);
    z.into_iter().map(|z| polish(c, &d, z)).collect()
}

pub fn rank(rows: &[Vec<f64>]) -> usize {
    // Each row scaled to its largest entry, so that equations of different sizes, like
    // 2E11·x = 1 and y = 2, are judged alike.
    let mut a: Vec<Vec<f64>> = rows
        .iter()
        .map(|row| {
            let size = row.iter().fold(0.0f64, |m, &v| m.max(libm::fabs(v)));
            let size = if size > 0.0 { size } else { 1.0 };
            row.iter().map(|v| v / size).collect()
        })
        .collect();
    let columns = a.first().map_or(0, Vec::len);
    let mut rank = 0;
    for col in 0..columns {
        if rank == a.len() {
            break;
        }
        let pivot = (rank..a.len())
            .max_by(|&i, &j| libm::fabs(a[i][col]).total_cmp(&libm::fabs(a[j][col])))
            .unwrap_or(rank);
        if libm::fabs(a[pivot][col]) <= 1e-10 {
            continue;
        }
        a.swap(rank, pivot);
        for row in rank + 1..a.len() {
            let factor = a[row][col] / a[rank][col];
            for k in col..columns {
                a[row][k] -= factor * a[rank][k];
            }
        }
        rank += 1;
    }
    rank
}

#[derive(PartialEq, Debug)]
pub enum System {
    Unique(Vec<f64>),
    None,
    Infinite,
}

pub fn linear_system(matrix: &[Vec<f64>], rhs: &[f64]) -> System {
    let augmented: Vec<Vec<f64>> = matrix
        .iter()
        .zip(rhs)
        .map(|(row, &b)| row.iter().copied().chain([b]).collect())
        .collect();
    let (r, ra) = (rank(matrix), rank(&augmented));
    if r == rhs.len() {
        if let Some(x) =
            solve::linear_system(matrix, rhs).filter(|x| x.iter().all(|v| v.is_finite()))
        {
            return System::Unique(x.into_iter().map(snap).collect());
        }
    }
    if ra > r {
        System::None
    } else {
        System::Infinite
    }
}

pub const SAMPLES: usize = 2000;

pub fn solutions(f: &mut dyn FnMut(f64) -> f64, a: f64, b: f64, limit: usize) -> Vec<f64> {
    let mut found = solve::roots(f, a, b, SAMPLES, limit);
    let step = (b - a) / SAMPLES as f64;
    let mut sizes: Vec<f64> = (0..=SAMPLES)
        .map(|i| libm::fabs(f(a + step * i as f64)))
        .filter(|v| v.is_finite())
        .collect();
    librecalc_numeric::sort_f64(&mut sizes);
    let typical = sizes.get(sizes.len() / 2).copied().unwrap_or(1.0);
    let tolerance = 1e-9 * (1.0 + typical);
    for (x, y) in solve::extrema(&mut |x| libm::fabs(f(x)), a, b, SAMPLES, false, limit) {
        if found.len() >= limit {
            break;
        }
        if y <= tolerance && !found.iter().any(|r| libm::fabs(r - x) <= 2.0 * step) {
            found.push(x);
        }
    }
    librecalc_numeric::sort_f64(&mut found);
    found
        .into_iter()
        .map(|x| {
            let n = snap(x);
            if n != x && libm::fabs(f(n)) <= libm::fabs(f(x)) {
                n
            } else {
                x
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equations_of_different_sizes_have_a_unique_solution() {
        let matrix = [vec![2e11, 0.0], vec![0.0, 1.0]];
        let System::Unique(x) = linear_system(&matrix, &[1.0, 2.0]) else {
            panic!("not unique");
        };
        assert!((x[0] - 5e-12).abs() < 1e-20 && x[1] == 2.0);
        let singular = [vec![1.0, 2.0], vec![2.0, 4.0]];
        assert_eq!(linear_system(&singular, &[1.0, 2.0]), System::Infinite);
        assert_eq!(linear_system(&singular, &[1.0, 3.0]), System::None);
    }
}
