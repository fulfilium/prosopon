//! `#[derive(Parts)]` on a struct with one field per part.
//!
//! ```ignore
//! #[derive(Parts)]
//! struct State {
//!     #[place(shared = "tasks")] tasks: Tasks,
//!     #[place(view)] count: Set<u32>,
//! }
//! ```
//!
//! writes `StateKnown` (each field as `KnownPart<_>`), `StateEvent` (one variant per field, holding that part's
//! event), a marker `StateTasks` for each field (a `Field`), a function `State::tasks(event) -> Update<State>`
//! for each field, and `Parts for State`. Exactly one field is shared, and a part that has one writer cannot be.

use proc_macro::TokenStream;
use proc_macro2::{Ident, Span};
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr, parse_macro_input};

enum Where {
    View,
    Device,
    Shared(LitStr),
}

fn camel(name: &str) -> String {
    name.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

fn place(attrs: &[syn::Attribute], field: &Ident) -> syn::Result<Where> {
    let attr = attrs
        .iter()
        .find(|a| a.path().is_ident("place"))
        .ok_or_else(|| {
            syn::Error::new(
                field.span(),
                "a part needs #[place(view | device | shared = \"..\")]",
            )
        })?;
    let mut found = None;
    attr.parse_nested_meta(|m| {
        found = Some(if m.path.is_ident("view") {
            Where::View
        } else if m.path.is_ident("device") {
            Where::Device
        } else if m.path.is_ident("shared") {
            Where::Shared(m.value()?.parse()?)
        } else {
            return Err(m.error("view, device or shared = \"..\""));
        });
        Ok(())
    })?;
    found.ok_or_else(|| syn::Error::new(field.span(), "empty #[place]"))
}

#[proc_macro_derive(Parts, attributes(place))]
pub fn parts(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new(input.ident.span(), "Parts is for a struct"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new(
            input.ident.span(),
            "Parts is for named fields",
        ));
    };
    let state = &input.ident;
    let vis = &input.vis;
    let known = Ident::new(&format!("{state}Known"), Span::call_site());
    let event = Ident::new(&format!("{state}Event"), Span::call_site());
    let v = quote!(::viewtree::state);

    let mut names = Vec::new();
    let mut tys = Vec::new();
    let mut variants = Vec::new();
    let mut markers = Vec::new();
    let mut places = Vec::new();
    let mut shared = Vec::new();
    let mut sharing = Vec::new();
    for f in &fields.named {
        let name = f.ident.clone().ok_or_else(|| {
            syn::Error::new(syn::spanned::Spanned::span(f), "a part is a named field")
        })?;
        let at = place(&f.attrs, &name)?;
        let variant = Ident::new(&camel(&name.to_string()), name.span());
        markers.push(Ident::new(&format!("{state}{variant}"), name.span()));
        places.push(match &at {
            Where::View => quote!(#v::Place::View),
            Where::Device => quote!(#v::Place::Device),
            Where::Shared(s) => quote!(#v::Place::Shared(#s)),
        });
        let is_shared = matches!(at, Where::Shared(_));
        sharing.push(if is_shared {
            quote!(Some(e))
        } else {
            quote!({
                let _ = e;
                None
            })
        });
        if is_shared {
            shared.push((name.clone(), f.ty.clone()));
        }
        names.push(name);
        tys.push(f.ty.clone());
        variants.push(variant);
    }
    let [(shared_name, shared_ty)] = shared.as_slice() else {
        return Err(syn::Error::new(state.span(), "exactly one part is shared"));
    };
    let one_writer = quote_spanned_assert(shared_ty, &v);

    Ok(quote! {
        #[derive(Debug, Clone, Default, PartialEq)]
        #vis struct #known { #(pub #names: #v::KnownPart<#tys>,)* }

        #[derive(Debug, Clone, PartialEq)]
        #vis enum #event { #(#variants(<#tys as #v::Part>::Event),)* }

        #one_writer

        impl #v::Parts for #state {
            type Known = #known;
            type Event = #event;
            type Shared = #shared_ty;
            fn place(event: &#event) -> #v::Place {
                match event { #(#event::#variants(_) => #places,)* }
            }
            fn apply(known: &mut #known, event: &#event) {
                match event {
                    #(#event::#variants(e) => <#tys as #v::Part>::apply(&mut known.#names.value, e),)*
                }
            }
            fn shared(known: &mut #known) -> &mut #v::KnownPart<#shared_ty> {
                &mut known.#shared_name
            }
            fn shared_event(event: &#event) -> Option<&<#shared_ty as #v::Part>::Event> {
                match event { #(#event::#variants(e) => #sharing,)* }
            }
        }

        #(
            #vis struct #markers;
            impl #v::Field<#state> for #markers {
                type P = #tys;
                fn get(known: &#known) -> &#v::KnownPart<#tys> { &known.#names }
                fn put(e: <#tys as #v::Part>::Event) -> #event { #event::#variants(e) }
            }
        )*

        impl #state {
            #(
                #[must_use]
                #vis fn #names(e: <#tys as #v::Part>::Event) -> #v::Update<#state> {
                    #v::Update(vec![#event::#variants(e)])
                }
            )*
        }
    })
}

/// A part with one writer is never the shared one: a compile error, not a runtime check.
fn quote_spanned_assert(ty: &syn::Type, v: &proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    quote! {
        const _: () = assert!(
            !matches!(<#ty as #v::Part>::WRITERS, #v::Writers::One),
            "a shared part has more than one writer"
        );
    }
}
