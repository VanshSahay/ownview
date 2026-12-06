# ownview

See what your Rust code does while it runs. Trace every move, borrow and drop on a timeline, and practise with 46 ownership and borrowing labs. Runs locally.

```
cargo run
```

Open the URL it prints (`http://127.0.0.1:7777/?t=…`). Docs live at `/docs` in the running app and in [web/docs.html](web/docs.html).

- `src/lib.rs`: the tracer (`Own`, `run`)
- `src/`: local runner (std only, no dependencies)
- `web/`: landing page, lab, docs
- `labs/`: one text file per lab

The runner compiles and runs the code you type, with your permissions and no sandbox. It binds to 127.0.0.1 and requires a per-launch token.

Headings use Geist Pixel (SIL Open Font License, see `web/fonts/LICENSE-Geist.txt`).
