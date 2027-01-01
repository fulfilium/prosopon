# Changelog

- The tiles host (`prosopon/tiles.ts`) asks for a pressed page's focus before the page hears the press, so where a link or
  a button leads with `place.go` keeps it. An application can delete its own way around the focus going back, such as
  calling `preventDefault` or putting off `go`. Neither `preventDefault` nor `stopPropagation` in a page keeps it from
  taking the focus now. A link that opens another window from a page without the focus now leaves that page next in the
  order of focus, so closing what opened comes back to it.
