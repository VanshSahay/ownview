# ownview

**See what your Rust code does while it runs.** Step through every create, move, borrow and drop on a timeline, fix real borrow-checker errors, and practise with 46 ownership labs. Runs locally. Free and open source.

![Stepping through a move](assets/demo.gif)

## Try it

```
cargo install --git https://github.com/VanshSahay/ownview
ownview
```

Needs Rust 1.82+ on macOS or Linux. It opens your browser at a private `127.0.0.1` URL. From a clone, `cargo run` does the same.

Not ready to install? `ownview export site` builds a static **replay** site with every lab's recorded trace (no runner needed), which you can host anywhere.

## What you get

- **A timeline per value:** owns, borrowed, mutably borrowed, moved, dropped, with the matching source line highlighted at each step.
- **46 labs** in six groups: Ownership, Borrowing, Scopes & drops, Lifetimes, Shared ownership (Rc), and 13 compiler-error challenges.
- **Predict the outcome** before you run: will it compile?
- **Real compiler errors** with a jump to the line and a link to the error docs.
- **Scratch experiment, capture export and import** for your own code.

![Lab view](assets/lab.png)
![A compiler error challenge](assets/error.png)

## Use it on your own code

### Without changing anything

```sh
ownview analyze src/main.rs     # one file
ownview analyze .               # a Cargo project (add --bin <name> if it has several targets)
```

This compiles your code and reads the borrow checker's own data (MIR and NLL facts), then shows every move, borrow and drop per function, with each borrow ending on the line rustc says it ends. It is static: one path per function, no values. It relies on rustc's unstable `-Z` dump flags (via `RUSTC_BOOTSTRAP=1`), tested on 1.99. Analyzing a Cargo project runs its `build.rs` and proc macros, so only analyze code you trust.

### With the tracer

Wrap your program in `ownview::run` and create values with `Own`. The guards are real references, so rustc enforces the usual rules.

```rust
use ownview::Own;

fn main() {
    ownview::run(|| {
        let mut s = Own::new("s", String::from("hi"));
        s.borrow_mut().push('!');
        let t = s.mv("t");
        println!("{}", *t.borrow());
    });
}
```

Full API, lab format and capture format: [web/docs.html](web/docs.html), or `/docs` in the running app.

## Limits

- Moves are only recorded through `.mv()`; a plain `let t = s;` can't be observed at run time.
- Names are typed by hand, and the log is per thread.
- The runner compiles and runs the code you type, with your permissions and no sandbox. It listens on `127.0.0.1` only and needs a per-launch token. Do not expose the port.

## Contributing

A lab is one text file in [labs/](labs/):

```
Category|Title
One or two sentences shown above the editor.
---
use ownview::Own;
...
```

`ownview export site` runs every lab and fails if a compile-error lab stops failing with its error code, or a working lab stops producing events. CI runs it on every push. Use `OWNVIEW_LABS=labs ownview` to see edits without rebuilding.

## Licence

MIT, see [LICENSE](LICENSE). Headings use Geist Pixel under the SIL Open Font License, see `web/fonts/LICENSE-Geist.txt`.
