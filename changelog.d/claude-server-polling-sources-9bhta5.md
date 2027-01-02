# Changelog

- A server that holds a letter back until it has news for the page is said to `sources.over` as `"WhenNews"`: `sources.over(posts, "WhenNews")`. Its line is then asked again with no rest after each stored answer. A server that answers at once is said nothing, and its line rests five seconds as before. An application that stops and starts a line after each answer to lose the rest removes that wrapper, and makes the line of such a server with `sources.over`: `store` and `page` are for a server that answers at once.
- Breaking: the Prodrome is at revision 9c835599. To upgrade, move your own `rev` of the Prodrome to `9c8355994b0ab674fcf95e4b263d523d6778835e` together with that of Prosopon.
