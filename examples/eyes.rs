//! Checks the model against numbers from the official implementation: eyes MODEL REF.json
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let e = tearsheet::eyes::Eyes::open(a[1].as_ref()).unwrap();
    println!("open {:?}", t.elapsed());
    let r: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
    let dot = |a: &[f32], b: &serde_json::Value| a.iter().zip(b.as_array().unwrap()).map(|(a, b)| a * b.as_f64().unwrap() as f32).sum::<f32>();
    let texts: Vec<String> = r["texts"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().into()).collect();
    for (i, x) in texts.iter().enumerate() { let t = std::time::Instant::now(); let v = e.read(std::slice::from_ref(x)); println!("{:.5}  {:?}  {x}", dot(&v[0], &r["text_vecs"][i]), t.elapsed()); }
    let px = std::fs::read(a[2].replace(".json", ".rgb")).unwrap();
    let pics: Vec<Vec<u8>> = px.chunks_exact(e.side() * e.side() * 3).map(|c| c.to_vec()).collect();
    for n in [1, 4] { let t = std::time::Instant::now(); let mut o = vec![]; for c in pics.chunks(n) { o.extend(e.see(c)); } println!("{n} at a time: {:?} each; {:?}", t.elapsed() / pics.len() as u32, o.iter().enumerate().map(|(i, v)| dot(v, &r["pic_vecs"][i])).collect::<Vec<_>>()); }
}
