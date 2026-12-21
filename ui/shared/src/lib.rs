// SPDX-License-Identifier: GPL-3.0-only

//! `#[shared("symbol")]` puts a function in the shared library: the library exports it under
//! `symbol`, and apps call it there instead of linking their own copy. Methods and functions that
//! mention `Self` name their type: `#[shared("symbol", Type)]`.
//!
//! The linker checks names, not types, so the app's declaration and the library's definition are
//! both made from the one signature written here.

use proc_macro::TokenStream;
use proc_macro2::{Group, TokenStream as Tokens, TokenTree};
use quote::{ToTokens, format_ident, quote};
use syn::{
    FnArg, ItemFn, LitStr, Pat, PatIdent, Token, Type, parse::Parser, parse_macro_input,
    punctuated::Punctuated, spanned::Spanned,
};

#[proc_macro_attribute]
pub fn shared(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as ItemFn);
    match expand(arguments.into(), function) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn expand(arguments: Tokens, function: ItemFn) -> syn::Result<Tokens> {
    let (symbol, owner) = parse_arguments(arguments)?;
    let signature = &function.sig;
    if !signature.generics.params.is_empty() || signature.generics.where_clause.is_some() {
        return Err(syn::Error::new(
            signature.generics.span(),
            "a shared function cannot be generic",
        ));
    }
    if signature.asyncness.is_some()
        || signature.constness.is_some()
        || signature.variadic.is_some()
    {
        return Err(syn::Error::new(
            signature.span(),
            "a shared function must be a plain fn",
        ));
    }
    let owner = |span| {
        owner.clone().ok_or_else(|| {
            syn::Error::new(
                span,
                "this uses Self: name its type, #[shared(\"symbol\", Type)]",
            )
        })
    };
    // Items inside the shim cannot see Self, so it is spelled out.
    let concrete = |tokens: Tokens, span| -> syn::Result<Tokens> {
        if mentions_self(tokens.clone()) {
            Ok(replace_self(tokens, &owner(span)?))
        } else {
            Ok(tokens)
        }
    };

    let (mut declared, mut passed, mut app_inputs) = (
        Vec::new(),
        Vec::new(),
        Punctuated::<FnArg, Token![,]>::new(),
    );
    for (index, input) in signature.inputs.iter().enumerate() {
        match input {
            FnArg::Receiver(receiver) => {
                let owner = owner(receiver.span())?;
                let reference = receiver.reference.as_ref().map(|(and, _)| and);
                let mutability = receiver
                    .reference
                    .as_ref()
                    .and(receiver.mutability.as_ref());
                if receiver.colon_token.is_some() {
                    return Err(syn::Error::new(
                        receiver.span(),
                        "write the receiver as self, &self or &mut self",
                    ));
                }
                declared.push(quote!(this: #reference #mutability #owner));
                passed.push(quote!(self));
                let (and, mutability, this) = (reference, mutability, &receiver.self_token);
                app_inputs.push(syn::parse_quote!(#and #mutability #this));
            }
            FnArg::Typed(typed) => {
                let name = match &*typed.pat {
                    Pat::Ident(PatIdent {
                        ident,
                        by_ref: None,
                        subpat: None,
                        ..
                    }) => ident.clone(),
                    _ => format_ident!("argument{index}"),
                };
                let ty = concrete(typed.ty.to_token_stream(), typed.ty.span())?;
                declared.push(quote!(#name: #ty));
                passed.push(quote!(#name));
                let ty = &typed.ty;
                app_inputs.push(syn::parse_quote!(#name: #ty));
            }
        }
    }
    let output = concrete(signature.output.to_token_stream(), signature.output.span())?;

    let ItemFn {
        attrs,
        vis,
        sig,
        block,
    } = &function;
    let mut app_signature = sig.clone();
    app_signature.inputs = app_inputs;
    Ok(quote! {
        #[cfg(all(target_os = "none", not(feature = "shared-library")))]
        #(#attrs)*
        #vis #app_signature {
            unsafe extern "Rust" {
                #[link_name = #symbol]
                fn shared_function(#(#declared),*) #output;
            }
            unsafe { shared_function(#(#passed),*) }
        }

        #[cfg(any(not(target_os = "none"), feature = "shared-library"))]
        #[cfg_attr(target_os = "none", unsafe(export_name = #symbol))]
        #(#attrs)*
        #vis #sig #block
    })
}

fn parse_arguments(arguments: Tokens) -> syn::Result<(LitStr, Option<Type>)> {
    let parser = |input: syn::parse::ParseStream| {
        let symbol: LitStr = input.parse()?;
        let owner = if input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            Some(input.parse::<Type>()?)
        } else {
            None
        };
        input.parse::<Option<Token![,]>>()?;
        Ok((symbol, owner))
    };
    parser.parse2(arguments)
}

fn mentions_self(tokens: Tokens) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(ident) => ident == "Self",
        TokenTree::Group(group) => mentions_self(group.stream()),
        _ => false,
    })
}

fn replace_self(tokens: Tokens, owner: &Type) -> Tokens {
    tokens
        .into_iter()
        .flat_map(|token| match token {
            TokenTree::Ident(ident) if ident == "Self" => owner.to_token_stream(),
            TokenTree::Group(group) => {
                let mut replaced =
                    Group::new(group.delimiter(), replace_self(group.stream(), owner));
                replaced.set_span(group.span());
                TokenTree::Group(replaced).into()
            }
            token => token.into(),
        })
        .collect()
}
