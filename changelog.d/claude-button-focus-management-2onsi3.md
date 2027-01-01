# Changelog

- The tiles host (`prosopon/tiles.ts`) gives a pressed page the focus before the page hears the press, so where a link or
  a button leads with `place.go` keeps it. An application can delete its own way around the focus going back, such as
  calling `preventDefault` or putting off `go`. A `preventDefault` in a page no longer keeps the page from taking the
  focus, and neither does `stopPropagation`. A link pressed in a page that did not have the focus now leaves that page
  next in the order of focus, so closing what opened comes back to it.
