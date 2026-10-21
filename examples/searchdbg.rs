use chess::board::Position;
use chess::moves::generate_legal;
fn main() {
    let fen = "4k3/8/3p4/3N4/8/8/8/4K3 b - - 0 1";
    let a = Position::from_fen(fen).unwrap();
    let b = Position::from_fen(fen).unwrap();
    let ma: Vec<String> = generate_legal(&a).iter().map(|m| m.uci()).collect();
    let mb: Vec<String> = generate_legal(&b).iter().map(|m| m.uci()).collect();
    println!("a ({}) = {:?}", ma.len(), ma);
    println!("b ({}) = {:?}", mb.len(), mb);
    // та же позиция, но собранная make_move
    let start = Position::from_fen("4k3/8/3p4/3p4/8/2N5/8/4K3 w - - 0 1").unwrap();
    let mv = generate_legal(&start).into_iter().find(|m| m.uci() == "c3d5").unwrap();
    let c = chess::moves::make_move(&start, &mv);
    let mc: Vec<String> = generate_legal(&c).iter().map(|m| m.uci()).collect();
    println!("c ({}) = {:?}  fen={}", mc.len(), mc, c.to_fen());
}
