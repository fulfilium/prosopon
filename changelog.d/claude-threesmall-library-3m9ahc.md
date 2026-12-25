# Changelog

- The keyboard's ring is one rule of `components.css`, in the action colour, on every part and on a page's own elements. A program changes nothing; a rule of its own that only gave the ring that colour can go.
- `components` has `seen_only` (a picture that a screen reader passes over), `heard_only` and `heard_news` (words that are heard and not seen), and the law `components::laws::seen_once_and_heard_once`; `viewtree::Attr` has `Inert`, which `seen_only` sets. A program changes nothing, unless it matches every `Attr`: it adds the arm `Inert`. A program that hid a word from one sense with its own style rules can use these and delete the rules.
- A refusal that the harness makes (`Page.refuseRequests`), and the 502 of `loseResponses`, reach a page whose server is at another address, which was told nothing. A program changes nothing; a `fetch` that a scene replaced to answer a refusal of its own can go.
