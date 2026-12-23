//! Write the PDF of an invoice: `cargo run --example invoice -- ID OUT.pdf`, with the data folder in `ORDER_STUDIO_DATA`.
use order_studio::paths::Paths;
use order_studio::session::Session;
use order_studio::store::invoices;
use order_studio::ui::{ctx, invoices::make_pdf};

fn main() {
    let mut args = std::env::args().skip(1);
    let id = args.next().and_then(|a| a.parse().ok()).expect("the id of the invoice");
    let out = args.next().expect("the file to write");
    ctx::start(Session::open(Paths::from_env()).unwrap_or_else(|e| panic!("{}", e.0)));
    let start = std::time::Instant::now();
    let inv = ctx::with_session(|s| invoices::get(&s.db, id)).unwrap_or_else(|e| panic!("{}", e.0));
    std::fs::write(&out, make_pdf(&inv).unwrap_or_else(|e| panic!("{}", e.0))).expect("written");
    println!("{out}: {:?}", start.elapsed());
}
