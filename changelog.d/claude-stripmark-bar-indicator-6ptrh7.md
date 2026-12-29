# Changelog

- `Topline::alone(bar, inside)` draws the bar and its panel with no page under them, for an app that draws its pages another way.
- An app says the bar's columns and the panel's place in its own stylesheet, on an element around the bar: `--topline-wide`, `--topline-way`, `--topline-news`, `--topline-act`, `--topline-tabs`, `--topline-tabs-room`, `--panel-wide` and `--panel-sides`. Without them the bar is as before.
- The bar keeps its words under what a phone has at its top (`safe-area-inset-top`).
