//! Make-PS5-game-file: turns a player's own decrypted 3DS game into <program id>.ps5.prx, the file the PS5 app loads to
//! run that game at full speed. everything happens on the player's computer, and the file is the game's own code: it's
//! for that player's PS5 only, never to be shared

mod prx;
mod update;
mod zig;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use recomp3ds::compile::{self, Compiler};
use recomp3ds::{build, Mods};

const TOOL: &[u8] = include_bytes!("../ps5-native-tool.exe");
const FLAGS: &[&str] = &[
    "-march=znver2", "-fPIC", "-fvisibility=hidden", "-fno-stack-protector", "-fno-plt", "-fdenormal-fp-math=ieee",
    "-fno-sanitize=all",
];

/// the games this makes a file for: the program id the app runs, and its name
const GAMES: &[(u64, &str)] = &[
    (0x0004_0000_0005_3F00, "Super Mario 3D Land (Europe)"),
    (0x0004_0000_000A_5F00, "Paper Mario: Sticker Star (Europe)"),
    (0x0004_0000_000D_9000, "Mario & Luigi: Dream Team Bros. (Europe)"),
];

const DREAM_TEAM: u64 = 0x0004_0000_000D_9000;

struct Tools { cc: Compiler, linker: Command }

/// zig, which brings a compiler and a linker for the PS5's kind of processor, or an LLVM named in PS5_LLVM
fn tools() -> Result<Tools, String> {
    if let Some(bin) = std::env::var_os("PS5_LLVM").map(PathBuf::from) {
        return Ok(Tools { cc: Compiler::new(bin.join("clang.exe"), &["-target", "x86_64-unknown-linux-gnu", "-nostdlibinc"]), linker: Command::new(bin.join("ld.lld.exe")) });
    }
    let folder = zig::tools_dir(None).ok_or("Windows has no local app data folder")?;
    let zig = match zig::installed(&folder) {
        Some(zig) => zig,
        None => {
            println!("A C compiler is needed: downloading Zig from ziglang.org (about 100 MB, once)...");
            let last = std::cell::Cell::new(0);
            let zig = zig::download(&folder, &|done| {
                let tenth = (done * 10.0) as u32;
                if tenth > last.replace(tenth) { println!("  {}%", tenth * 10); }
            }, &AtomicBool::new(false))?;
            println!("  done");
            zig
        }
    };
    let mut linker = Command::new(&zig.program);
    linker.arg("ld.lld");
    let mut cc = zig;
    cc.leading.extend(["-target", "x86_64-linux-musl"].map(str::to_owned));
    Ok(Tools { cc, linker })
}

fn run(command: &mut Command, what: &str) -> Result<(), String> {
    let output = command.output().map_err(|error| format!("{what} could not start, {error}"))?;
    if output.status.success() { return Ok(()); }
    Err(format!("{what} failed:\n{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

fn make(rom: &Path, update: Option<&Path>, to: &Path, work: &Path) -> Result<PathBuf, String> {
    let title = recomp3ds::rom::Title::load(rom).map_err(|error| error.to_string())?;
    let id = title.program_id();
    drop(title);
    let Some((_, name)) = GAMES.iter().find(|(game, _)| *game == id) else {
        return Err(format!("this is game {id:016X}, and there is no PS5 app for it. The PS5 apps are for:\n{}", GAMES.iter().map(|(id, name)| format!("  {id:016X}  {name}")).collect::<Vec<_>>().join("\n")));
    };
    println!("{name}\n");
    let changes = update.map(|update| update::Changes::read(rom, update)).transpose()?;
    if let Some(changes) = &changes { println!("With the update, version {}.\n", changes.version); }
    let files = |path: &str| changes.as_ref()?.module(path);
    let mods = changes.as_ref().map_or_else(Mods::default, |changes| Mods { code: Some(&changes.code), exheader: Some(&changes.exheader), romfs: Some(&files) });
    let Tools { mut cc, mut linker } = tools()?;
    cc.leading.extend(FLAGS.iter().map(|flag| flag.to_string()));
    let write = |name: &str, bytes: &[u8]| { let path = work.join(name); std::fs::write(&path, bytes).map(|()| path).map_err(|error| format!("{name} can't be written, {error}")) };

    println!("1 of 3: turning the game's code into C...");
    let made = build::generate(rom, |_| work.to_owned(), None, mods, &|_| {})?;
    let mut sources = made.sources;
    write("game_module.h", include_bytes!("../data/game_module.h"))?;
    write("game_module.c", format!("#define GAME_ID 0x{id:016X}ULL\n{}", include_str!("../data/game_module.c")).as_bytes())?;
    // the few functions it uses, all of which become plain instructions
    write("string.h", include_bytes!("../data/string.h"))?;
    write("math.h", include_bytes!("../data/math.h"))?;
    sources.push("game_module.c".to_owned());

    println!("2 of 3: compiling it (several minutes, the computer will be busy)...");
    let tenths = std::sync::atomic::AtomicUsize::new(0);
    let objects = compile::objects(&cc, work, &sources, &|done, total| {
        let tenth = done * 10 / total;
        if tenths.fetch_max(tenth, std::sync::atomic::Ordering::Relaxed) < tenth { println!("  {}%", tenth * 10); }
        true
    }, true)?;

    println!("3 of 3: making the PS5 file...");
    let tool = write("ps5-native-tool.exe", TOOL)?;
    let script = write("library.ld", include_bytes!("../data/library.ld"))?;
    // stands in for the PS5's own libkernel, which the file asks for one harmless function
    let stub = write("stub.c", b"int getpid(void) { return 1; }\n")?;
    std::fs::create_dir_all(work.join("stubs")).map_err(|error| error.to_string())?;
    let (stub_object, stub_library) = (work.join("stub.o"), work.join("stubs").join("libkernel.so"));
    run(Command::new(&cc.program).args(&cc.leading).arg("-fvisibility=default").args(["-O2", "-c"]).arg(&stub).arg("-o").arg(&stub_object), "the compiler")?;
    let (linker_program, before): (PathBuf, Vec<_>) = (linker.get_program().into(), linker.get_args().map(|a| a.to_owned()).collect());
    run(Command::new(linker_program).args(before).args(["--shared", "-soname", "libkernel.sprx", "-o"]).arg(&stub_library).arg(&stub_object), "the linker")?;
    let (pie, elf, file_name) = (work.join("pie.elf"), work.join("game.elf"), format!("{id:016X}.ps5.prx"));
    linker.current_dir(work).arg("-T").arg(&script);
    linker.args(["-pie", "--eh-frame-hdr", "--strip-debug", "-z", "max-page-size=0x4000", "-init=_init", "-fini=_fini", "-e", "_init", "-o"]).arg(&pie);
    // names from the folder: a Windows command line is short, and a big game has hundreds of files
    linker.args(objects.iter().filter_map(|object| object.file_name())).arg("--as-needed").arg(&stub_library);
    run(&mut linker, "the linker")?;
    run(Command::new(&tool).args(["link", "--in"]).arg(&pie).arg("--out").arg(&elf).arg("--stub").arg(&stub_library)
        .args(["--module-sdk", "0x02000009", "--companion-sdk", "0x08050001", "--file-name", &file_name, "--component", "game_module.o"]), "the PS5 linker")?;
    let mut library = std::fs::read(&elf).map_err(|error| error.to_string())?;
    prx::make_library(&mut library)?;
    let count = prx::check(&library).map_err(|error| format!("the file came out wrong ({error}), so it wasn't kept: a bad one could crash the PS5"))?;
    std::fs::write(&elf, &library).map_err(|error| error.to_string())?;
    let signed = work.join("signed.prx");
    run(Command::new(&tool).args(["self", "--sign", "--in"]).arg(&elf).arg("--out").arg(&signed), "the PS5 packer")?;
    let result = to.join(&file_name);
    let whole = prx::with_end(std::fs::read(&signed).map_err(|error| error.to_string())?);
    std::fs::write(&result, whole).map_err(|error| format!("{} can't be written, {error}", result.display()))?;
    println!("  checked: well formed, {count} places");
    Ok(result)
}

fn main() {
    println!("Makes the PS5 game file from your own decrypted 3DS game (.cia, .3ds, .cci or .cxi).\nNever share the file it makes: it's the game's own code.\n");
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let given = args.next();
    let asked = given.is_none();
    let Some(rom) = given.or_else(|| {
        println!("Pick your game in the window that opens...");
        rfd::FileDialog::new().set_title("Pick your decrypted 3DS game").add_filter("3DS game", &["cia", "3ds", "cci", "cxi"]).pick_file()
    }) else { return };
    // <game> [update.cia] [folder]: an update can come second
    let mut second = args.next();
    let mut update = second.take_if(|path| path.is_file());
    if asked && update.is_none() && recomp3ds::rom::Title::load(&rom).is_ok_and(|title| title.program_id() == DREAM_TEAM) {
        let yes = rfd::MessageDialog::new().set_title("Game update").set_buttons(rfd::MessageButtons::YesNo)
            .set_description("Do you also use this game's 1.1 update on your PS5 (update.cia)?\n\nYes: pick it next. No: the file is made for the game without it.").show();
        if yes == rfd::MessageDialogResult::Yes {
            update = rfd::FileDialog::new().set_title("Pick the update").add_filter("3DS update", &["cia"]).pick_file();
            if update.is_none() { return }
        }
    }
    let to = second.or_else(|| args.next()).or_else(|| std::env::current_exe().ok()?.parent().map(Path::to_owned)).unwrap_or_default();
    let to = std::path::absolute(&to).unwrap_or(to);
    // a folder of its own, new each time, so clearing it away can't touch anything else
    let work = std::env::temp_dir().join(format!("ps5-game-file-{}", std::process::id()));
    let result = std::fs::create_dir(&work).map_err(|error| format!("{} can't be made, {error}", work.display())).and_then(|()| {
        let result = make(&rom, update.as_deref(), &to, &work);
        let _ = std::fs::remove_dir_all(&work); // the game's code as C, none of it stays
        result
    });
    match &result {
        Ok(file) => println!("\nDONE: {}\nCopy it to your PS5, into the app's folder in /data/homebrew, next to eboot.bin.", file.display()),
        Err(error) => println!("\nIT DIDN'T WORK: {error}"),
    }
    if asked {
        println!("\nPress Enter to close.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    std::process::exit(result.is_err() as i32);
}
