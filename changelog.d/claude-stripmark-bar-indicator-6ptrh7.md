# Changelog

- The middle of an app's bar has a mark: a shape for what the matter asks of the person (`Matter`: nothing, under way, needs you, failed), and a stroke through it where the app says `Network::Offline` (`viewtree::replica`). It stands before every form of the words, so a narrow window hides neither, and each shape can be told from the others without colour. A quiet bar is an empty ring beside its chevron in place of the chevron alone. In a window narrower than 56rem the words take the room of the chevron.
- Breaking: `News::Said` has two more fields, `matter` and `network`. To upgrade, ONE way: write what the words are about, for example `matter: Matter::Failed, network: Network::Online`, and say the same in `longest`, because no screen reader hears the mark.
- The chevron in the middle of the bar, where it is shown, points down to the panel that it opens, and up when the panel is open.
- `Topline::alone(bar, inside)` draws the bar and its panel with no page under them, for an app that draws its pages another way.
- An app says the bar's columns and the panel's place in its own stylesheet, on an element around the bar: `--topline-wide`, `--topline-way`, `--topline-news`, `--topline-act`, `--topline-tabs`, `--topline-tabs-room`, `--panel-wide` and `--panel-sides`. Without them the bar is as before.
- The bar keeps its words under what a phone has at its top (`safe-area-inset-top`).
- The bar of the recipes page says when the box is out of reach: a stroke through its mark, and the word "Offline".
