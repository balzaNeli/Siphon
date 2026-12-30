//! Test-only subprocess compiled by media.rs. No shell or external tools required.
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

fn fail(message: &str) -> ! {
    eprintln!("ERROR: {message}");
    std::process::exit(1)
}

fn stream(folder: &Path, name: &str, size: u64, slow: bool) {
    let path = folder.join(name);
    if !path.exists() {
        let part = folder.join(format!("{name}.part"));
        let mut file = File::options()
            .append(true)
            .create(true)
            .open(&part)
            .unwrap();
        let mut done = file.metadata().unwrap().len();
        while done < size {
            done += 100;
            file.write_all(&[0; 100]).unwrap();
            println!("[siphon] downloading {done} {size} NA");
            if slow {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        drop(file);
        fs::rename(part, path).unwrap();
    }
    println!("[siphon] finished {size} {size} NA");
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args[0] == "--version" {
        println!("2099.01.01-fake");
        return;
    }
    let url = args.last().unwrap();
    let case = url.rsplit('/').next().unwrap();
    match case {
        "missing" => fail("HTTP Error 404: Not Found"),
        "unsupported" => fail(&format!("Unsupported URL: {url}")),
        "flaky" => fail("unable to download video data: Connection reset by peer"),
        _ => {}
    }
    if args.iter().any(|arg| arg == "--dump-single-json") {
        let json = match case {
            "playlist" => r#"{"_type":"playlist","title":"mix","entries":[]}"#,
            _ => {
                r#"{"_type":"video","title":"Clip: one/two","ext":"mp4","requested_formats":[{"filesize":600},{"filesize":400}]}"#
            }
        };
        println!("{json}");
        return;
    }
    let folder = Path::new(&args[args.iter().position(|arg| arg == "-P").unwrap() + 1]);
    fs::write(folder.parent().unwrap().join("args.log"), args.join(" ")).unwrap();
    stream(folder, "video.f1.mp4", 600, case == "slow");
    stream(folder, "audio.f2.m4a", 400, case == "slow");
    File::create(folder.join("Clip one-two.mp4"))
        .unwrap()
        .set_len(1000)
        .unwrap();
    fs::remove_file(folder.join("video.f1.mp4")).unwrap();
    fs::remove_file(folder.join("audio.f2.m4a")).unwrap();
}
