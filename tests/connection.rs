//! The whole program against an imitation of the command station server.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::thread;
use std::time::Duration;

fn serve(l: &TcpListener, data: &[&[u8]]) -> TcpStream {
    let (mut s, _) = l.accept().unwrap();
    for d in data {
        s.write_all(d).unwrap();
        thread::sleep(Duration::from_millis(30));
    }
    s
}

#[test]
fn listens_reconnects_and_sends_nothing() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = l.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        // first connection: fragmented messages, a bad checksum, flickering sensor 32
        let mut data: Vec<&[u8]> = vec![
            b"VERSION Test 1\r\nRECEI",
            b"VE 83 7C\r\n",
            b"RECEIVE B2 0F 70 33\r\n",
        ];
        let flicker: &[u8] = b"RECEIVE B2 0F 70 32\r\nRECEIVE B2 0F 60 22\r\n";
        data.extend([flicker; 8]);
        drop(serve(&l, &data));
        // second connection: check that the client keeps silent
        let mut s = serve(&l, &[b"RECEIVE B2 02 70 3F\r\n"]);
        s.set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        match s.read(&mut [0; 16]) {
            Err(e) => assert!(
                matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
                "{e}"
            ),
            Ok(n) => assert_eq!(n, 0, "the program sent something"),
        }
        s
    });
    let plan = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/layout.json");
    let record = std::env::temp_dir().join(format!("hradlo-{}.lnlog", std::process::id()));
    let path = record.to_str().unwrap();
    let run = |a: &[&str]| {
        let v = Command::new(env!("CARGO_BIN_EXE_hradlo"))
            .args(["--language", "en", "--plan", plan])
            .args(a)
            .output()
            .unwrap();
        assert!(v.status.success(), "{}", String::from_utf8_lossy(&v.stderr));
        String::from_utf8(v.stdout).unwrap()
    };
    let live = run(&[&address, "--messages", "--seconds", "4", "--record", path]);
    server.join().unwrap();
    for expected in [
        "track power on",
        "wrong checksum",
        "LS6 occupied (Lipová 3)",
        "lost connections: 1",
        "bad: 1",
        "flickers",
    ] {
        assert!(live.contains(expected), "missing {expected:?}:\n{live}");
    }
    let again = run(&["--replay", path]);
    std::fs::remove_file(&record).unwrap();
    assert!(
        again.contains("LS32") && again.contains("dropouts 7"),
        "{again}"
    );
}
