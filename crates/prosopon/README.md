# prosopon

The face a program shows. `prosopon` is the vocabulary between a page program and the host that
runs it, for a page that is a model, an update and a view (`viewtree::Program`). It knows nothing
of any application, and no crate of this repository but `viewtree` stands under it.

## Use

A page's `update` returns `Effect`s, which are data the host performs, and the host answers with
`Input`s. Each ask a page makes is its own type `A`; the host names it by a `viewtree::Handle`
(`Slot` tells which kind of input the ask comes back as).

- `Effect<A, P, X>`: the verbs every host performs (`Get`, `Post`, `Go`, `Back`, `Toast` (of a `ToastKind`), `Announce` (words for a screen reader, `Polite` or `Assertive`), `Timer`,
  `Focus`, `Scroll`, `Copy`, …). `P` is what a POST carries. `X` holds the effects of one
  application, as `Effect::Other(x)`; it implements `Asks` so that `Effect::map` maps its asks too.
- `Waits<A, T>`: an ask `A` of such an effect, or the source of a stream of the application's own, with the type `T` that
  the page's script says back. `Waits::with(case, context)` makes the ask, `says(case, context, from)` the subscription, and
  `answered` and `heard` read what was said. On a page that names `X` in `plain.mount<S, V, C, X>`, a script that says
  another type does not compile.
- `Input<C, H, A, S, B>`: the host's context `C`, a move of the address (`Moved`, which is the person's
  and never waits), a held reading, an answer, or a stream's frame.
  `C` is the application's context and reads as flattened members of the JSON object.
- `Reply<H, A>`: an input whose answer text the host hands over beside it.
- `Sub<L, W>` and `Listening`: the sources a page listens to at a model. `L` names the readings
  the host keeps of its own, and `W` what a stream comes from (a path unless the application says
  otherwise), of which the page makes the address. A key is no source: the view hears it (`viewtree::El::strokes`).
- `Opened<C, A>` and `Nothing`: a page's flags.
- `answered`, `read` and `Held`: the default reading of an answer, which fails in words.
- `component` and `search`: a query string as `encodeURIComponent` spells it.

An application fixes the parameters once, in aliases (`crates/prosopon-example/src/lib.rs` is the example),
and the generated TypeScript names the application's part (`AppEffect<A>`, `Local`, `KeyKind`,
`Context`) where the Rust has a parameter.
