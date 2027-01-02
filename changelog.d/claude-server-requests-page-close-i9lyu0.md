# Changelog

- A source that talks with a server (`sources.over`, `store`, `page`, `fetching`, `thread.over`) tells no word and asks nothing once it is stopped. Before, a source stopped by the word that told an answer, or while an answer was read, went on asking every five seconds and kept its page in memory. An application that wraps a line to stop it again removes the wrapper.
