//! Updates against an imitation of GitHub on this computer. The program itself is the new
//! version. With HRADLO_PACKAGE=file the package made for a release is installed instead,
//! see `.github/workflows/build.yml`.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;

use hradlo::updates::{Updates, PACKAGE};
use serde_json::json;
use sha2::{Digest, Sha256};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PROGRAM: &str = env!("CARGO_BIN_EXE_hradlo");

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("hradlo-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Folder(folder.canonicalize().unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(file: PathBuf, contents: &[u8]) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, contents).unwrap();
}

fn run(c: &mut Command) -> String {
    let o = c.output().unwrap();
    assert!(o.status.success(), "{c:?}: {o:?}");
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Returns its address with a slash at the end.
fn server(files: impl FnOnce(&str) -> HashMap<&'static str, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", listener.local_addr().unwrap());
    let files = files(&address);
    thread::spawn(move || {
        for c in listener.incoming().flatten() {
            let mut lines = BufReader::new(&c).lines().map_while(Result::ok);
            let first = lines.next().unwrap_or_default();
            lines.take_while(|l| !l.is_empty()).for_each(drop);
            let path = first.split(' ').nth(1).unwrap_or("/");
            let (state, body) = match files.get(&path[1..]) {
                Some(f) if f.starts_with(b"http://") => ("302 Found", &f[..]),
                Some(f) => ("200 OK", &f[..]),
                None => ("404 Not Found", &b"nothing"[..]),
            };
            let to = match state {
                "302 Found" => format!("Location: {}\r\n", String::from_utf8_lossy(body)),
                _ => String::new(),
            };
            let head = format!(
                "HTTP/1.1 {state}\r\n{to}Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = (&c).write_all(head.as_bytes());
            let _ = (&c).write_all(body);
        }
    });
    address
}

/// GitHub with one release, whose package can have a wrong checksum.
fn github(package: Vec<u8>, sum_of: &[u8]) -> String {
    let sum: String = Sha256::digest(sum_of)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    server(|address| {
        let release = json!({"tag_name": format!("v{VERSION}"), "body": "The last one.", "assets": [
            {"name": "other", "size": 1, "digest": null, "browser_download_url": address},
            {"name": PACKAGE, "size": package.len(), "digest": format!("sha256:{sum}"),
             "browser_download_url": format!("{address}package")},
        ]});
        HashMap::from([
            ("latest", release.to_string().into_bytes()),
            ("package", package),
        ])
    })
}

/// The same contents as `tools/build_*.sh` make, only smaller.
fn make_package(folder: &Path) -> Vec<u8> {
    let program = fs::read(PROGRAM).unwrap();
    let file = folder.join(PACKAGE.unwrap());
    if cfg!(target_os = "macos") {
        let app = folder.join("disk/Hradlo.app/Contents");
        fs::create_dir_all(app.join("MacOS")).unwrap();
        fs::copy(PROGRAM, app.join("MacOS/hradlo")).unwrap();
        write(app.join("Resources/decoders/definitions.bin"), b"new");
        let mut c = Command::new("hdiutil");
        c.args(["create", "-quiet", "-fs", "HFS+", "-srcfolder"]);
        run(c.arg(folder.join("disk")).arg(&file));
    } else if cfg!(windows) {
        fs::write(&file, program).unwrap();
    } else {
        fs::create_dir_all(folder.join("hradlo")).unwrap();
        fs::copy(PROGRAM, folder.join("hradlo/hradlo")).unwrap();
        write(folder.join("hradlo/decoders/definitions.bin"), b"new");
        let mut c = Command::new("tar");
        run(c.arg("-czf").arg(&file).arg("-C").arg(folder).arg("hradlo"));
    }
    fs::read(file).unwrap()
}

/// An older version that is already installed. Returns its program and definitions.
fn install_old(folder: &Path) -> (PathBuf, PathBuf) {
    let (program, definitions) = if cfg!(target_os = "macos") {
        let app = folder.join("My Hradlo.app/Contents");
        (
            app.join("MacOS/hradlo"),
            app.join("Resources/decoders/definitions.bin"),
        )
    } else {
        let app = folder.join("app");
        write(app.join("unins000.exe"), b"");
        let name = if cfg!(windows) {
            "Hradlo.exe"
        } else {
            "my-hradlo"
        };
        (app.join(name), app.join("decoders/definitions.bin"))
    };
    write(program.clone(), b"old");
    write(definitions.clone(), b"old");
    write(definitions.with_file_name("removed later"), b"old");
    (program, definitions)
}

fn updates(address: &str, program: &Path) -> Updates {
    Updates {
        latest: format!("{address}latest"),
        history: format!("{address}history"),
        page: format!("{address}page"),
        packages: address.into(),
        version: "0.0.1".into(),
        program: program.into(),
    }
}

#[test]
fn update_of_an_installed_program() {
    let (made, installed) = (Folder::new("package"), Folder::new("installed"));
    let package = make_package(&made.0);
    let (program, definitions) = install_old(&installed.0);
    let u = updates(&github(package.clone(), &package), &program);
    let release = u.check().unwrap().expect("a newer version");
    assert_eq!(release.version, VERSION);
    assert!(u.can_install(&release));
    let percent = AtomicU64::new(0);
    let progress = |p| percent.store(p, Ordering::SeqCst);

    // the user has closed the application
    let stopped = u.install(&release, &AtomicBool::new(true), &progress);
    assert!(stopped.is_err());
    assert_eq!(fs::read(&program).unwrap(), b"old");

    let go_on = AtomicBool::new(false);
    let start = u.install(&release, &go_on, &progress).unwrap();
    assert_eq!(percent.load(Ordering::SeqCst), 100);
    if cfg!(windows) {
        // here the installer does the rest
        assert_eq!(fs::read(start.get_program()).unwrap(), package);
        u.clean();
        assert!(!Path::new(start.get_program()).exists());
        return;
    }
    let said = run(Command::new(&program).arg("--version"));
    assert_eq!(said.trim(), format!("Hradlo {VERSION}"));
    assert_eq!(fs::read(&definitions).unwrap(), b"new");
    assert!(!definitions.with_file_name("removed later").exists());
    // nothing else is left there
    let place = if cfg!(target_os = "macos") {
        &installed.0
    } else {
        program.parent().unwrap()
    };
    let mut left: Vec<_> = fs::read_dir(place)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    if cfg!(target_os = "macos") {
        assert_eq!(left, ["My Hradlo.app"]);
        assert!(start.get_args().any(|a| a == installed.0.join(&left[0])));
    } else {
        assert_eq!(left, ["decoders", "my-hradlo", "unins000.exe"]);
        assert_eq!(start.get_program(), program);
    }
    // the same version is not offered again
    let same = Updates {
        version: VERSION.into(),
        ..u
    };
    assert_eq!(same.check(), Ok(None));
}

#[test]
fn damaged_package_changes_nothing() {
    let installed = Folder::new("damaged");
    let (program, definitions) = install_old(&installed.0);
    let go_on = AtomicBool::new(false);
    // one changed on the way, and one that is no package at all
    let mut texts = Vec::new();
    for sum_of in [&b"original"[..], b"damaged"] {
        let u = updates(&github(b"damaged".to_vec(), sum_of), &program);
        let release = u.check().unwrap().unwrap();
        match u.install(&release, &go_on, &|_| {}) {
            Err(e) => texts.push(e),
            // only the installer itself finds that out
            Ok(_) => assert!(cfg!(windows) && sum_of == b"damaged"),
        }
        assert_eq!(fs::read(&program).unwrap(), b"old");
        assert_eq!(fs::read(&definitions).unwrap(), b"old");
        u.clean();
    }
    assert!(texts[0].contains("the file is damaged"), "{texts:?}");
}

#[test]
fn no_answer_from_github() {
    let program = PathBuf::from(PROGRAM);
    let empty = server(|_| HashMap::new());
    assert!(updates(&empty, &program).check().is_err());
    let nonsense = server(|_| HashMap::from([("latest", b"<html>".to_vec())]));
    assert!(updates(&nonsense, &program).check().is_err());
    assert!(updates("http://127.0.0.1:1/", &program).check().is_err());
}

/// GitHub refuses to describe the release when it has been asked too often.
#[test]
fn version_from_the_page_of_the_release() {
    let program = PathBuf::from(PROGRAM);
    let github = |version: &'static str| {
        server(|address| {
            HashMap::from([
                ("page", format!("{address}tag/{version}").into_bytes()),
                ("tag/v99.0.1", b"page".to_vec()),
                ("tag/v0.0.1", b"page".to_vec()),
                ("tag/trial", b"page".to_vec()),
            ])
        })
    };
    let u = updates(&github("v99.0.1"), &program);
    let release = u.check().unwrap().expect("a newer version");
    assert_eq!(release.version, "99.0.1");
    // nothing to compare the package with
    assert!(!u.can_install(&release));
    assert_eq!(updates(&github("v0.0.1"), &program).check(), Ok(None));
    assert!(updates(&github("trial"), &program).check().is_err());
}

/// The user sees also the news of the versions they have skipped, but no others.
#[test]
fn news_of_all_skipped_versions() {
    let program = PathBuf::from(PROGRAM);
    let one = |version: &str| json!({"tag_name": format!("v{version}"), "body": format!("- In {version}")});
    let github = |history: Option<serde_json::Value>| {
        server(|_| {
            let mut files = HashMap::from([("latest", one("0.3.0").to_string().into_bytes())]);
            files.extend(history.map(|h| ("history", h.to_string().into_bytes())));
            files
        })
    };
    let news = |history| {
        let release = updates(&github(history), &program).check().unwrap();
        let news = release.expect("a newer version").news.into_iter();
        news.map(|n| (n.version.clone(), n.lines()[0].1.clone()))
            .collect::<Vec<_>>()
    };
    let expected = |v: &[&str]| -> Vec<(String, String)> {
        v.iter()
            .map(|v| (v.to_string(), format!("In {v}")))
            .collect()
    };
    let all = ["0.2.0", "0.4.0", "0.3.0", "0.0.1", "0.10.0"].map(one);
    assert_eq!(news(Some(json!(all))), expected(&["0.3.0", "0.2.0"]));
    // no list, or not the right one: at least the last version
    assert_eq!(news(None), expected(&["0.3.0"]));
    assert_eq!(news(Some(json!({"message": "no"}))), expected(&["0.3.0"]));
}

/// The package that goes to a release, on the system it is for.
#[test]
#[ignore = "needs HRADLO_PACKAGE"]
fn package_for_a_release() {
    let file = std::env::var("HRADLO_PACKAGE").expect("HRADLO_PACKAGE=file");
    let package = fs::read(&file).unwrap();
    let installed = Folder::new("release");
    let (program, definitions) = install_old(&installed.0);
    let uninstaller = program.with_file_name("unins000.exe");
    if cfg!(windows) {
        // a real installation, then its files are made old
        fs::remove_file(&uninstaller).unwrap();
        install(&file, uninstaller.parent().unwrap());
        assert!(uninstaller.exists());
        fs::write(&definitions, "old").unwrap();
        write(definitions.with_file_name("removed later"), b"old");
    }
    let u = updates(&github(package.clone(), &package), &program);
    let release = u.check().unwrap().unwrap();
    let mut start = u
        .install(&release, &AtomicBool::new(false), &|_| {})
        .unwrap();
    if cfg!(windows) {
        assert!(start.status().unwrap().success());
    }
    let said = run(Command::new(&program).arg("--version"));
    assert_eq!(said.trim(), format!("Hradlo {VERSION}"));
    let size = fs::metadata(&definitions).unwrap().len();
    assert_eq!(
        size,
        fs::metadata("data/decoders/definitions.bin").unwrap().len()
    );
    assert!(!definitions.with_file_name("removed later").exists());
    if cfg!(windows) {
        // the installer has started the new version
        thread::sleep(std::time::Duration::from_secs(3));
        run(Command::new("taskkill").args(["/F", "/IM", "Hradlo.exe"]));
        thread::sleep(std::time::Duration::from_secs(1));
        let mut c = Command::new(&uninstaller);
        run(c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]));
    }
}

fn install(file: &str, folder: &Path) {
    let folder = folder.display().to_string();
    let folder = folder.trim_start_matches(r"\\?\");
    let mut c = Command::new(file);
    c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
    run(c.arg(format!("/DIR={folder}")));
}
