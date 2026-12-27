//! `#[derive(Parts)]` on a struct with one field per part.
//!
//! ```ignore
//! #[derive(Parts)]
//! #[store(Shelf<Tasks, Session, Server>)]
//! struct State {
//!     #[place(shared = "tasks")] tasks: Tasks,
//!     #[place(shared = "tasks")] added: Added,
//!     #[place(view)] count: Set<u32>,
//! }
//! ```
//!
//! writes `StateKnown` (each field as `KnownPart<_>`), `StateEvent` (one variant per field, holding that part's
//! event), a marker `StateTasks` for each field (a `Field`), a function `State::tasks(event) -> Update<State>` for
//! each field, and `Parts for State`. When some field is shared it also writes `StateReplica` (the store, and for
//! each shared field who computes it), `Shared for State` and `SharedField` for each shared field's marker; every shared field names the one store, `#[store(..)]`
//! is asked for then and only then, and a part that has one writer cannot be shared. A struct with no shared field
//! names no store.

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

/// The store the struct's `#[store(..)]` names, which a struct with a shared part must name and no other may.
fn store(input: &DeriveInput, shared: bool) -> syn::Result<Option<syn::Type>> {
    let attr = input.attrs.iter().find(|a| a.path().is_ident("store"));
    match (attr, shared) {
        (Some(attr), true) => attr.parse_args().map(Some),
        (None, false) => Ok(None),
        (None, true) => Err(syn::Error::new(
            input.ident.span(),
            "Parts needs #[store(..)] naming the shared parts' store",
        )),
        (Some(attr), false) => Err(syn::Error::new_spanned(
            attr,
            "no part is shared, so there is no store to name",
        )),
    }
}

#[proc_macro_derive(Parts, attributes(place, store))]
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
    let replica = Ident::new(&format!("{state}Replica"), Span::call_site());
    let v = quote!(::viewtree::state);

    let Gathered {
        names,
        tys,
        variants,
        markers,
        places,
        sharing,
        shared,
    } = gather(state, fields, &v)?;
    let store_ty = store(input, !shared.is_empty())?;
    let write = store_ty.as_ref().map_or_else(
        || quote!(::core::convert::Infallible),
        |store_ty| quote!(<#store_ty as ::viewtree::replica::Store>::Event),
    );
    let sharing_impl = match &store_ty {
        Some(store_ty) => shared_impl(&Sharing {
            state,
            vis,
            known: &known,
            event: &event,
            replica: &replica,
            store: store_ty,
            shared: &shared,
            variants: &variants,
            sharers: &sharing,
            v: &v,
        }),
        None => quote!(),
    };

    Ok(quote! {
        #[derive(Debug, Clone, Default, PartialEq)]
        #vis struct #known { #(pub #names: #v::KnownPart<#tys>,)* }

        #[derive(Debug, Clone, PartialEq)]
        #vis enum #event { #(#variants(<#tys as #v::Part>::Event),)* }

        impl #v::Parts for #state {
            type Known = #known;
            type Event = #event;
            type Write = #write;
            fn place(event: &#event) -> #v::Place {
                match event { #(#event::#variants(_) => #places,)* }
            }
            fn apply(known: &mut #known, event: &#event) {
                match event {
                    #(#event::#variants(e) => <#tys as #v::Part>::apply(&mut known.#names.value, e),)*
                }
            }
        }

        #sharing_impl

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
                    #v::Update::over::<#markers>([e])
                }
            )*
        }
    })
}

/// Each part's name, type, event variant, marker, place and whether its event is the store's, and the shared parts.
struct Gathered {
    names: Vec<Ident>,
    tys: Vec<syn::Type>,
    variants: Vec<Ident>,
    markers: Vec<Ident>,
    places: Vec<proc_macro2::TokenStream>,
    sharing: Vec<proc_macro2::TokenStream>,
    /// The shared parts, which all name one store.
    shared: Vec<SharedPart>,
}

/// A shared part's name, type and marker.
struct SharedPart {
    name: Ident,
    ty: syn::Type,
    marker: Ident,
}

fn gather(
    state: &Ident,
    fields: &syn::FieldsNamed,
    v: &proc_macro2::TokenStream,
) -> syn::Result<Gathered> {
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
        let marker = Ident::new(&format!("{state}{variant}"), name.span());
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
        if let Where::Shared(lit) = &at {
            let part = SharedPart {
                name: name.clone(),
                ty: f.ty.clone(),
                marker: marker.clone(),
            };
            shared.push((part, lit.clone()));
        }
        markers.push(marker);
        names.push(name);
        tys.push(f.ty.clone());
        variants.push(variant);
    }
    if let Some((_, first)) = shared.first()
        && let Some((_, other)) = shared.iter().find(|(_, s)| s.value() != first.value())
    {
        return Err(syn::Error::new(
            other.span(),
            "every shared part names the one store",
        ));
    }
    let shared = shared.into_iter().map(|(part, _)| part).collect();
    Ok(Gathered {
        names,
        tys,
        variants,
        markers,
        places,
        sharing,
        shared,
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

/// What the `Shared` impl of a struct with a shared part is written from.
struct Sharing<'a> {
    state: &'a Ident,
    vis: &'a syn::Visibility,
    known: &'a Ident,
    event: &'a Ident,
    replica: &'a Ident,
    store: &'a syn::Type,
    shared: &'a [SharedPart],
    variants: &'a [Ident],
    sharers: &'a [proc_macro2::TokenStream],
    v: &'a proc_macro2::TokenStream,
}

/// `StateReplica` and `Shared for State`: written only when a part is shared.
fn shared_impl(of: &Sharing) -> proc_macro2::TokenStream {
    let Sharing {
        state,
        vis,
        known,
        event,
        replica,
        store: store_ty,
        shared,
        variants,
        sharers,
        v,
    } = of;
    let shared_names: Vec<_> = shared.iter().map(|part| &part.name).collect();
    let shared_tys: Vec<_> = shared.iter().map(|part| &part.ty).collect();
    let shared_markers = shared.iter().map(|part| &part.marker);
    let one_writer = shared_tys.iter().map(|ty| quote_spanned_assert(ty, v));
    let r = quote!(::viewtree::replica);
    quote! {
        /// The store the shared parts are written to, and who computes each.
        #[derive(Clone)]
        #vis struct #replica {
            pub store: #store_ty,
            #(pub #shared_names: #r::Computes<#store_ty, #shared_tys>,)*
        }

        #(#one_writer)*

        #(impl #v::SharedField<#state> for #shared_markers {})*

        impl #v::Shared for #state {
            type Store = #store_ty;
            type Replica = #replica;
            fn shared_event(event: &#event) -> Option<&<#store_ty as #r::Store>::Event> {
                match event { #(#event::#variants(e) => #sharers,)* }
            }
            fn store(replica: &#replica) -> &#store_ty {
                &replica.store
            }
            fn store_mut(replica: &mut #replica) -> &mut #store_ty {
                &mut replica.store
            }
            fn read(replica: &#replica, writes: &#r::Writes<<#store_ty as #r::Store>::Event>, known: &mut #known, network: #r::Network) -> Result<#r::Heads, String> {
                let mut saw = #r::Heads::new();
                #(
                    let reading = replica.#shared_names.read(&replica.store, writes)?;
                    #r::stands(&mut saw, reading.at.as_ref());
                    known.#shared_names = reading.known(network);
                )*
                Ok(saw)
            }
            fn join(replica: &mut #replica, from: &::viewtree::state::Holder, answer: &<#store_ty as #r::Store>::Answer) -> Result<#r::Joined, String> {
                #(let #shared_names = replica.#shared_names.answered(answer)?;)*
                let answered = #r::Store::join(&mut replica.store, from, answer)?;
                #(replica.#shared_names.heard(&replica.store, #shared_names)?;)*
                Ok(answered)
            }
            fn readings(replica: &#replica) -> Vec<String> {
                [#(replica.#shared_names.asks(),)*]
                    .into_iter()
                    .flatten()
                    .map(str::to_owned)
                    .collect()
            }
        }
    }
}
