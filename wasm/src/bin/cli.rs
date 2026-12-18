// Versión de prueba en la terminal: demparse-cli archivo.dem > salida.json
fn main() {
    let path = std::env::args().nth(1).expect("uso: cli archivo.dem");
    let bytes = std::fs::read(path).expect("no se pudo leer el archivo");
    match demparse::parse_bytes(&bytes) { Ok(s) => println!("{}", s), Err(e) => { eprintln!("error: {}", e); std::process::exit(1) } }
}
