// COMMENT-MARKER: explain the Windows icon resource embedding and why it is Windows-only.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/accugb.ico");
        res.compile().unwrap();
    }
}
