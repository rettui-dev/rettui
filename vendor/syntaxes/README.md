# Extra syntaxes

Syntax definitions for languages that syntect's bundled set lacks: TOML, INI,
Dockerfile, Kotlin, Swift and Zig. They are used by `src/syntax.rs`, next to
the bundled set, to colour the files of a repository.

- **Provenance:** written for rettui, from the languages' own grammars and not
  copied from any other syntax package. They are small on purpose (comments,
  strings, numbers, keywords, types, function names, and for the config
  formats, sections and keys). They are under rettui's licence (`LICENSE`).
- **`extra.packdump`:** the `.sublime-syntax` files compiled into syntect's
  dump format, which is what rettui embeds. rettui does not link syntect's YAML
  loader (it pulls in the unmaintained `yaml-rust`), so the files are compiled
  here, not at run time. After changing a `.sublime-syntax` file, rebuild it:

      cd vendor/syntaxes/gen
      cargo run --locked -- .. ../extra.packdump

  `gen` is a separate crate, outside rettui's workspace and build.
- **Adding a language:** add its file here, add the scopes it uses to the rules
  in `src/syntax.rs` if they are new, rebuild the dump, and add a test in
  `src/syntax.rs`.
