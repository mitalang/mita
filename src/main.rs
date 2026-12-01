use std::collections::{HashMap, HashSet};
use std::env;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};

fn main() {
    let mut args: Vec<String> = env::args().collect();
    let force_run = args.len() > 1 && args[1] == "domu";
    if force_run {
        args.remove(1);
    }
    if !force_run && args.len() > 1 && args[1] == "sada" {
        match mita::backend::build::run_cli(&args[2..]) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
    }

    if !force_run && args.len() > 1 && args[1] == "lsp" {
        match mita::lsp::run() {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprintln!("mita lsp: {}", e);
                std::process::exit(1);
            }
        }
    }

    if !force_run && args.len() > 1 && args[1] == "dada" {
        match handle_fmt(&args[2..]) {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprintln!("mita dada: {}", e);
                std::process::exit(1);
            }
        }
    }

    let pkg_main = if !force_run && args.len() > 1 && args[1] == "tiga" {
        match handle_pkg(&args[2..]) {
            Ok(PkgAction::InitDone) | Ok(PkgAction::InstallDone) => std::process::exit(0),
            Ok(PkgAction::Run(path)) => Some(path),
            Err(err) => {
                eprintln!("mita tiga: {}", err);
                std::process::exit(1);
            }
        }
    } else {
        None
    };

    enum Action {
        File(String),
        Eval(String),
    }

    let mut print_sexpr = false;
    let mut trace_calls = false;
    let mut sandboxed = false;
    let mut dump_bytecode = false;
    let mut profile = false;
    let mut debug = false;
    let mut debug_breaks = Vec::new();
    let mut do_prompt = true;
    let mut prompt_str = "> ".to_string();
    let mut actions = Vec::new();
    let mut script_args = Vec::new();
    let mut pass_args = false;
    let mut has_eval = false;

    if let Some(path) = pkg_main {
        actions.push(Action::File(path.display().to_string()));
        has_eval = true;
    } else {
    let mut i = 1;
    while i < args.len() {
        if pass_args {
            script_args.push(args[i].clone());
        } else {
            match args[i].as_str() {
                "-sexpr" => print_sexpr = true,
                "-trace" | "--trace" => trace_calls = true,
                "-sandbox" | "--sandbox" => sandboxed = true,
                "-dump-bytecode" | "--dump-bytecode" => dump_bytecode = true,
                "-profile" | "--profile" => profile = true,
                "--debug" | "-debug" => debug = true,
                "--break" | "-break" => {
                    i += 1;
                    if i >= args.len() {
                        eprintln!("mita: --break requires a line number");
                        std::process::exit(2);
                    }
                    match args[i].parse::<usize>() {
                        Ok(line) => debug_breaks.push(line),
                        Err(_) => {
                            eprintln!("mita: invalid breakpoint line '{}'", args[i]);
                            std::process::exit(2);
                        }
                    }
                }
                "-doprompt" => {
                    i += 1;
                    if i < args.len() {
                        do_prompt = match args[i].as_str() {
                            "0" | "false" => false,
                            "1" | "true" => true,
                            _ => true,
                        };
                    }
                }
                "-prompt" => {
                    i += 1;
                    if i < args.len() {
                        prompt_str = args[i].clone();
                    }
                }
                "-e" => {
                    i += 1;
                    if i >= args.len() {
                        eprintln!("mita: -e requires an expression");
                        std::process::exit(2);
                    }
                    actions.push(Action::Eval(args[i].clone()));
                    has_eval = true;
                }
                "-h" | "--help" => {
                    print_usage();
                    std::process::exit(0);
                }
                "-V" | "--version" => {
                    println!("mita {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                "--" => pass_args = true,
                file => actions.push(Action::File(file.to_string())),
            }
        }
        i += 1;
    }
    }

    mita::config(print_sexpr);
    std::panic::set_hook(Box::new(|info| {
        if SUPPRESS_EXPECTED_PANIC.with(|flag| flag.get()) {
            return;
        }
        eprintln!("internal panic: {}", info);
    }));

    let mut vm = mita::vm::VM::new();
    mita::vm::builtins::register_all(&mut vm);
    vm.trace_calls = trace_calls;
    vm.sandboxed = sandboxed;
    vm.profile = profile;
    vm.script_args = script_args;
    let macros = std::rc::Rc::new(std::cell::RefCell::new(
        mita::compiler::MacroEnv::new(),
    ));
    load_embedded_stdlib(&mut vm, macros.clone());
    if debug {
        vm.debug = Some(Box::new(CliDebugger::new(debug_breaks)));
    }

    for action in &actions {
        let result = catch_suppressed(|| match action {
            Action::File(file) => load(&mut vm, file, macros.clone(), dump_bytecode),
            Action::Eval(source) => {
                run_source(&mut vm, source, macros.clone(), dump_bytecode, "<expr>")
            }
        });
        if let Err(payload) = result {
            report_error(payload, &mut vm);
            std::process::exit(1);
        }
    }

    if profile {
        let counts = vm.profile_counts();
        if counts.is_empty() {
            eprintln!("profile: no closure calls");
        } else {
            eprintln!("profile:");
            for (name, count) in counts {
                eprintln!("  {} {}", count, name);
            }
        }
    }

    if has_eval {
        return;
    }

    let stdin = io::stdin();
    let reader = stdin.lock();
    let mut buffer = String::new();
    let mut history: Vec<String> = Vec::new();

    for line in reader.lines() {
        let mut line = line.unwrap();
        if buffer.is_empty() {
            let trimmed = line.trim();
            if let Some(prefix) = trimmed.strip_prefix('?') {
                let labels = mita::lsp::completion_labels(prefix.trim());
                if labels.is_empty() {
                    eprintln!("mita: no completions for '{}'", prefix.trim());
                } else {
                    println!("{}", labels.join("  "));
                }
                continue;
            }
            if trimmed == "!!" {
                line = history.last().cloned().unwrap_or_default();
                if line.is_empty() {
                    eprintln!("mita: no history");
                    continue;
                }
            } else if let Some(index) = trimmed
                .strip_prefix('!')
                .and_then(|digits| digits.parse::<usize>().ok())
            {
                if index == 0 || index > history.len() {
                    eprintln!("mita: history entry {} not found", index);
                    continue;
                }
                line = history[index - 1].clone();
            }
        }
        if line.trim().is_empty() && buffer.trim().is_empty() {
            continue;
        }
        if do_prompt {
            if buffer.is_empty() {
                print!("{}", prompt_str);
            } else {
                print!("... ");
            }
            io::stdout().flush().unwrap();
        }
        buffer.push_str(&line);
        buffer.push('\n');
        if source_incomplete(&buffer) {
            continue;
        }
        if let Some(message) = mita::lsp::paren_message(&buffer) {
            eprintln!("mita: {}", message);
            buffer.clear();
            continue;
        }

        let source = std::mem::take(&mut buffer);
        if !source.trim().is_empty() {
            history.push(source.trim().to_string());
        }
        let result =
            catch_suppressed(|| run_source(&mut vm, &source, macros.clone(), false, "<repl>"));
        if let Err(e) = result {
            if !report_error(e, &mut vm) {
                break;
            }
        }
    }

    if !buffer.trim().is_empty() {
        if let Some(message) = mita::lsp::paren_message(&buffer) {
            eprintln!("mita: {}", message);
            buffer.clear();
        }
    }
    if !buffer.trim().is_empty() {
        let result =
            catch_suppressed(|| run_source(&mut vm, &buffer, macros.clone(), false, "<repl>"));
        if let Err(e) = result {
            report_error(e, &mut vm);
        }
    }
}

fn source_incomplete(source: &str) -> bool {
    let mut chars = source.chars().peekable();
    let mut depth = 0i32;
    let mut block_depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut in_line_comment = false;

    while let Some(ch) = chars.next() {
        if in_line_comment {
            if ch == '\n' {
                in_line_comment = false;
            }
            continue;
        }
        if block_depth > 0 {
            if ch == '#' && chars.peek() == Some(&'|') {
                chars.next();
                block_depth += 1;
            } else if ch == '|' && chars.peek() == Some(&'#') {
                chars.next();
                block_depth -= 1;
            }
            continue;
        }
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            ';' => in_line_comment = true,
            '(' => depth += 1,
            ')' => depth -= 1,
            '#' => {
                if chars.peek() == Some(&'|') {
                    chars.next();
                    block_depth = 1;
                } else if chars.peek() == Some(&'\\') {
                    chars.next();
                    chars.next();
                }
            }
            _ => {}
        }
    }

    depth > 0 || block_depth > 0 || in_string
}

fn print_usage() {
    println!(
        "usage: mita [options] [file-or-dir ...] [-- script-args ...]\n\
         \n\
         arguments:\n\
         \x20 <file>           load a source file\n\
         \x20 <dir>            load all immediate *.mita files in <dir>\n\
         \n\
         options:\n\
         \x20 -e <expr>        evaluate an expression, print it, and exit\n\
         \x20 -sexpr           print s-expressions\n\
         \x20 --trace           trace closure calls and returns on stderr\n\
         \x20 --sandbox         disable FFI, shell, filesystem, and sockets\n\
         \x20 --dump-bytecode   print compiled bytecode before running\n\
         \x20 --profile         count closure calls and print a summary\n\
         \x20 --debug           pause in the bytecode debugger\n\
         \x20 --break <line>    add a source-line breakpoint (repeatable)\n\
         \n\
         subcommands:\n\
         \x20 domu [options] [file-or-dir ...]  run files or directories\n\
         \x20 sada [build options] ...  compile to a Linux ELF or ESP-IDF project\n\
         \x20   --target <triple|esp32...> select target\n\
         \x20   --emit-object            emit a relocatable object only\n\
         \x20 dada [--check] [-w] [file ...]  format source (stdin by default)\n\
         \x20 tiga zido [dir]   create mita.pkg and main.mita\n\
         \x20 tiga tomo [dir]   install locked manifest dependencies\n\
         \x20 tiga movo [dir]   update dependencies and rewrite the lock\n\
         \x20 tiga tigasi [dir] list locked packages\n\
         \x20 tiga mitosi <query> [dir] search registry packages\n\
         \x20 tiga valomovo [dir]      publish the project to a local registry\n\
         \x20 tiga domu [dir]   run the manifest main file\n\
         \x20 lsp                run the language server on stdin/stdout\n\
         \x20 -doprompt <0|1>  disable or enable the REPL prompt\n\
         \x20 -prompt <text>   set the REPL prompt\n\
         \x20 -h, --help       show this help\n\
         \x20 -V, --version    show the version"
    );
}

struct CliDebugger {
    breakpoints: HashSet<usize>,
    step: bool,
    started: bool,
    suspended: Option<(String, String, usize)>,
}

impl CliDebugger {
    fn new(breakpoints: Vec<usize>) -> Self {
        CliDebugger {
            breakpoints: breakpoints.into_iter().collect(),
            step: false,
            started: false,
            suspended: None,
        }
    }

    fn suspend_here(&mut self, info: &mita::vm::DebugInfo) {
        self.step = false;
        self.suspended = Some((info.function.clone(), info.file.clone(), info.line));
    }

    fn print_info(&self, info: &mita::vm::DebugInfo) {
        eprintln!(
            "break at {}:{}:{} in {} (pc={})",
            info.file, info.line, info.col, info.function, info.pc
        );
        eprintln!("  {}", info.instruction);
        eprintln!("{}", info.stack);
        if !info.registers.is_empty() {
            eprintln!("registers:");
            for (index, value) in &info.registers {
                eprintln!("  x{} = {}", index, value);
            }
        }
        if !info.cells.is_empty() {
            eprintln!("cells:");
            for (index, value) in &info.cells {
                eprintln!("  [{}] = {}", index, value);
            }
        }
    }

    fn print_breaks(&self) {
        if self.breakpoints.is_empty() {
            eprintln!("no breakpoints");
        } else {
            let mut lines: Vec<_> = self.breakpoints.iter().copied().collect();
            lines.sort_unstable();
            eprintln!(
                "breakpoints: {}",
                lines
                    .iter()
                    .map(|line| line.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
}

impl mita::vm::DebugHook for CliDebugger {
    fn should_pause(&mut self, function: &str, file: &str, _pc: usize, line: usize) -> bool {
        if !self.started {
            self.started = true;
            return true;
        }
        if self.step {
            return true;
        }
        if let Some((suspended_function, suspended_file, suspended_line)) = &self.suspended {
            if suspended_function == function
                && suspended_file == file
                && *suspended_line == line
            {
                return false;
            }
            self.suspended = None;
        }
        self.breakpoints.contains(&line)
    }

    fn on_pause(&mut self, info: &mita::vm::DebugInfo) {
        self.print_info(info);
        loop {
            eprint!("(debug) ");
            let _ = io::stderr().flush();
            let mut command = String::new();
            if io::stdin().read_line(&mut command).unwrap_or(0) == 0 {
                self.suspend_here(info);
                return;
            }
            let command = command.trim();
            match command {
                "" | "c" | "continue" => {
                    self.suspend_here(info);
                    return;
                }
                "s" | "step" => {
                    self.step = true;
                    self.suspended = None;
                    return;
                }
                "q" | "quit" | "exit" => std::process::exit(0),
                "bt" | "backtrace" => eprintln!("{}", info.stack),
                "i" | "info" => self.print_info(info),
                "b" | "break" => self.print_breaks(),
                "d" | "delete" => self.print_breaks(),
                "h" | "help" | "?" => {
                    eprintln!(
                        "commands: c/continue, s/step, b <line>, d <line>, bt, i, q"
                    );
                }
                other => {
                    let (verb, arg) = other.split_once(' ').unwrap_or((other, ""));
                    match verb {
                        "b" | "break" => {
                            if let Ok(line) = arg.trim().parse::<usize>() {
                                self.breakpoints.insert(line);
                                eprintln!("breakpoint added at line {}", line);
                            } else {
                                eprintln!("usage: b <line>");
                            }
                        }
                        "d" | "delete" => {
                            if let Ok(line) = arg.trim().parse::<usize>() {
                                self.breakpoints.remove(&line);
                                eprintln!("breakpoint removed at line {}", line);
                            } else {
                                eprintln!("usage: d <line>");
                            }
                        }
                        _ => eprintln!("unknown command '{}'; type h for help", other),
                    }
                }
            }
        }
    }
}

fn handle_fmt(args: &[String]) -> Result<i32, String> {
    let mut check = false;
    let mut write = false;
    let mut files: Vec<String> = Vec::new();
    let mut pass = false;
    for arg in args {
        if pass {
            files.push(arg.clone());
            continue;
        }
        match arg.as_str() {
            "--check" => check = true,
            "-w" | "--write" => write = true,
            "-h" | "--help" => {
                println!(
                    "usage: mita dada [--check] [-w|--write] [file ...]\n\
                     \n\
                     Without files, reads source from stdin and writes it to stdout.\n\
                     --check  print files whose formatting differs and exit 1\n\
                     -w       rewrite files in place"
                );
                return Ok(0);
            }
            "--" => pass = true,
            "-" => files.push("-".to_string()),
            other if other.starts_with('-') => {
                return Err(format!("unknown option '{}'", other));
            }
            other => files.push(other.to_string()),
        }
    }
    if check && write {
        return Err("--check and --write cannot be combined".to_string());
    }
    if files.is_empty() {
        if write {
            return Err("--write requires a file".to_string());
        }
        let mut input = String::new();
        io::stdin()
            .read_to_string(&mut input)
            .map_err(|err| format!("cannot read stdin: {}", err))?;
        let formatted = mita::format::format_source(&input)?;
        if check {
            if formatted != input {
                println!("stdin");
                return Ok(1);
            }
            return Ok(0);
        }
        print!("{}", formatted);
        return Ok(0);
    }
    if !check && !write && files.len() > 1 {
        return Err("format one file, or use --write/--check for several".to_string());
    }

    let mut changed = false;
    for file in &files {
        let input = if file == "-" {
            if write {
                return Err("--write cannot target stdin".to_string());
            }
            let mut input = String::new();
            io::stdin()
                .read_to_string(&mut input)
                .map_err(|err| format!("cannot read stdin: {}", err))?;
            input
        } else {
            std::fs::read_to_string(file)
                .map_err(|err| format!("cannot read {}: {}", file, err))?
        };
        let formatted =
            mita::format::format_source(&input).map_err(|err| format!("{}: {}", file, err))?;
        if check {
            if formatted != input {
                println!("{}", file);
                changed = true;
            }
        } else if write {
            if formatted != input {
                std::fs::write(file, formatted)
                    .map_err(|err| format!("cannot write {}: {}", file, err))?;
            }
        } else {
            print!("{}", formatted);
        }
    }
    Ok(if changed { 1 } else { 0 })
}

enum PkgAction {
    InitDone,
    InstallDone,
    Run(PathBuf),
}

fn handle_pkg(args: &[String]) -> Result<PkgAction, String> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    let pkg_dir = |index: usize| {
        args.get(index)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    match sub {
        "zido" => pkg_init(&pkg_dir(1)),
        "tomo" => pkg_install(&pkg_dir(1)),
        "movo" => pkg_update(&pkg_dir(1)),
        "domu" => pkg_run(&pkg_dir(1)),
        "tigasi" => pkg_list(&pkg_dir(1)),
        "mitosi" => {
            let query = args
                .get(1)
                .ok_or_else(|| "usage: mita tiga mitosi <query> [dir]".to_string())?;
            pkg_search(&pkg_dir(2), query)
        }
        "valomovo" => pkg_publish(&pkg_dir(1)),
        "" => Err("usage: mita tiga <zido|tomo|movo|tigasi|mitosi|valomovo|domu> [dir]".to_string()),
        other => Err(format!(
            "unknown subcommand '{}' (expected zido, tomo, movo, tigasi, mitosi, valomovo, or domu)",
            other
        )),
    }
}

fn pkg_init(dir: &Path) -> Result<PkgAction, String> {
    std::fs::create_dir_all(dir)
        .map_err(|err| format!("cannot create {}: {}", dir.display(), err))?;
    let manifest = dir.join("mita.pkg");
    let main = dir.join("main.mita");
    if manifest.exists() {
        return Err(format!("{} already exists", manifest.display()));
    }
    if main.exists() {
        return Err(format!("{} already exists", main.display()));
    }
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().replace('"', "_"))
        .unwrap_or_else(|| "app".to_string());
    std::fs::write(
        &manifest,
        format!(
            "; mita package manifest\n(mita-package\n  (name \"{}\")\n  (version \"0.1.0\")\n  (main \"main.mita\")\n  (paths \"lib\"))\n",
            name
        ),
    )
    .map_err(|err| format!("cannot write {}: {}", manifest.display(), err))?;
    std::fs::write(&main, "; main.mita\n(display \"hello from mita\")\n")
        .map_err(|err| format!("cannot write {}: {}", main.display(), err))?;
    Ok(PkgAction::InitDone)
}

fn pkg_install(dir: &Path) -> Result<PkgAction, String> {
    pkg_sync(dir, false)
}

fn pkg_update(dir: &Path) -> Result<PkgAction, String> {
    pkg_sync(dir, true)
}

fn pkg_sync(dir: &Path, update: bool) -> Result<PkgAction, String> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| format!("cannot open {}: {}", dir.display(), err))?;
    let manifest_path = root.join("mita.pkg");
    let manifest = mita::pkg::parse_manifest(&manifest_path)?;
    let installed = if update {
        mita::pkg::update(&root, &manifest)?
    } else {
        mita::pkg::install(&root, &manifest)?
    };
    if installed.is_empty() {
        println!("no dependencies");
    } else {
        for package in installed {
            let version = package
                .version
                .map(|version| version.to_string())
                .unwrap_or_else(|| "path".to_string());
            println!(
                "installed {} {} -> {}",
                package.name,
                version,
                package.directory.display()
            );
        }
    }
    Ok(PkgAction::InstallDone)
}

fn pkg_search(dir: &Path, query: &str) -> Result<PkgAction, String> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| format!("cannot open {}: {}", dir.display(), err))?;
    let manifest_path = root.join("mita.pkg");
    let manifest = mita::pkg::parse_manifest(&manifest_path)?;
    let packages = mita::pkg::search(&manifest, &root, query)?;
    if packages.is_empty() {
        println!("no packages matching '{}'", query);
    } else {
        for (name, versions) in packages {
            println!("{} {}", name, versions.join(" "));
        }
    }
    Ok(PkgAction::InstallDone)
}

fn pkg_publish(dir: &Path) -> Result<PkgAction, String> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| format!("cannot open {}: {}", dir.display(), err))?;
    let manifest_path = root.join("mita.pkg");
    let manifest = mita::pkg::parse_manifest(&manifest_path)?;
    let published = mita::pkg::publish(&root, &manifest)?;
    println!(
        "published {} {} -> {}",
        published.name,
        published.version.to_string(),
        published.directory.display()
    );
    Ok(PkgAction::InstallDone)
}

fn pkg_list(dir: &Path) -> Result<PkgAction, String> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| format!("cannot open {}: {}", dir.display(), err))?;
    let lock = mita::pkg::read_lock(&mita::pkg::lock_path(&root))?;
    if lock.is_empty() {
        println!("no locked packages");
    } else {
        for package in lock {
            let version = package
                .version
                .map(|version| version.to_string())
                .unwrap_or_else(|| "path".to_string());
            let source = match &package.source {
                mita::pkg::LockSource::Registry(path) => format!("registry {}", path),
                mita::pkg::LockSource::Path(path) => format!("path {}", path.display()),
            };
            println!("{} {} {}", package.name, version, source);
        }
    }
    Ok(PkgAction::InstallDone)
}

fn pkg_run(dir: &Path) -> Result<PkgAction, String> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| format!("cannot open {}: {}", dir.display(), err))?;
    let manifest_path = root.join("mita.pkg");
    let manifest = mita::pkg::parse_manifest(&manifest_path)?;

    std::env::set_current_dir(&root)
        .map_err(|err| format!("cannot enter {}: {}", root.display(), err))?;
    let mut search = manifest
        .paths
        .iter()
        .map(|path| {
            let path = PathBuf::from(path);
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        })
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>();

    if !manifest.dependencies.is_empty() || !manifest.dev_dependencies.is_empty() {
        let lock = mita::pkg::read_lock(&mita::pkg::lock_path(&root))?;
        if lock.is_empty() {
            return Err(
                "dependencies are not installed; run `mita tiga tomo` first".to_string(),
            );
        }
        for entry in lock {
            let package = match &entry.source {
                mita::pkg::LockSource::Registry(_) => {
                    let version = entry.version.ok_or_else(|| {
                        format!("installed package {} is missing a version", entry.name)
                    })?;
                    mita::pkg::installed_root(&root)
                        .join(&entry.name)
                        .join(version.to_string())
                }
                mita::pkg::LockSource::Path(path) => path.clone(),
            };
            if !package.is_dir() {
                return Err(format!(
                    "installed package {} is missing; run `mita tiga tomo`",
                    entry.name
                ));
            }
            search.push(package.display().to_string());
        }
    }

    if let Ok(existing) = std::env::var("MITA_PATH") {
        if !existing.is_empty() {
            search.push(existing);
        }
    }
    std::env::set_var("MITA_PATH", search.join(":"));

    let main = manifest.main.unwrap_or_else(|| "main.mita".to_string());
    let main_path = {
        let path = PathBuf::from(&main);
        if path.is_absolute() {
            path
        } else {
            root.join(path)
        }
    };
    if !main_path.is_file() {
        return Err(format!("main file not found: {}", main_path.display()));
    }
    Ok(PkgAction::Run(main_path))
}

fn load(
    vm: &mut mita::vm::VM,
    file: &str,
    macros: mita::compiler::SharedMacros,
    dump_bytecode: bool,
) {
    let path = Path::new(file);
    if path.is_dir() {
        load_directory(vm, path, macros, dump_bytecode);
        return;
    }
    load_file(vm, path, macros, dump_bytecode);
}

fn load_file(
    vm: &mut mita::vm::VM,
    path: &Path,
    macros: mita::compiler::SharedMacros,
    dump_bytecode: bool,
) {
    let content = std::fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("failed to read {}: {}", path.display(), err));
    run_source(
        vm,
        &content,
        macros,
        dump_bytecode,
        &path.display().to_string(),
    );
}

/// Load all immediate `*.mita` files in a directory. Files are read and their
/// `movoin` edges collected before any execution, then loaded in dependency
/// order. Circular imports are rejected before any file runs.
fn load_directory(
    vm: &mut mita::vm::VM,
    dir: &Path,
    macros: mita::compiler::SharedMacros,
    dump_bytecode: bool,
) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("failed to read directory {}: {}", dir.display(), err));
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.unwrap_or_else(|err| {
            panic!("failed to read directory {}: {}", dir.display(), err)
        });
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("mita") {
            let path = std::fs::canonicalize(&path).unwrap_or(path);
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        panic!("no .mita files found in {}", dir.display());
    }
    for file in dependency_order(&files) {
        load_file(vm, &file, macros.clone(), dump_bytecode);
    }
}

fn collect_imports(expr: &mita::Expr, out: &mut Vec<String>) {
    if let mita::Expr::Cons { lawa, kucha } = expr {
        if let Some(token) = lawa.get_atom() {
            if token.text == "movoin" {
                if let Some(arg) = kucha.lawa().get_atom() {
                    if arg.typ == mita::TokenType::String {
                        out.push(arg.text.clone());
                    }
                }
            }
        }
        collect_imports(lawa, out);
        collect_imports(kucha, out);
    }
}

fn file_imports(path: &Path) -> Vec<String> {
    let source = std::fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("failed to read {}: {}", path.display(), err));
    let mut parser = mita::Parser::new(&source);
    let mut imports = Vec::new();
    loop {
        match parser.skip_space() {
            '\n' => continue,
            '\0' => break,
            _ => {}
        }
        let expr = parser.list();
        collect_imports(&expr, &mut imports);
    }
    imports
}

fn dependency_order(files: &[PathBuf]) -> Vec<PathBuf> {
    let in_directory: HashSet<PathBuf> = files.iter().cloned().collect();
    let mut graph: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for file in files {
        let mut deps = Vec::new();
        for import in file_imports(file) {
            if let Some(resolved) =
                mita::compiler::Compiler::resolve_import_path(Some(file), &import)
            {
                if in_directory.contains(&resolved) {
                    deps.push(resolved);
                }
            }
        }
        deps.sort();
        deps.dedup();
        graph.insert(file.clone(), deps);
    }

    fn visit(
        file: &PathBuf,
        graph: &HashMap<PathBuf, Vec<PathBuf>>,
        state: &mut HashMap<PathBuf, u8>,
        stack: &mut Vec<PathBuf>,
        order: &mut Vec<PathBuf>,
    ) {
        match state.get(file).copied().unwrap_or(0) {
            2 => return,
            1 => {
                let start = stack.iter().position(|entry| entry == file).unwrap_or(0);
                let mut chain: Vec<String> = stack[start..]
                    .iter()
                    .map(|entry| {
                        entry
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| entry.display().to_string())
                    })
                    .collect();
                chain.push(
                    file.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| file.display().to_string()),
                );
                panic!("movoin: circular import: {}", chain.join(" -> "));
            }
            _ => {}
        }
        state.insert(file.clone(), 1);
        stack.push(file.clone());
        if let Some(deps) = graph.get(file) {
            for dep in deps {
                visit(dep, graph, state, stack, order);
            }
        }
        stack.pop();
        state.insert(file.clone(), 2);
        order.push(file.clone());
    }

    let mut state = HashMap::new();
    let mut stack = Vec::new();
    let mut order = Vec::new();
    for file in files {
        visit(file, &graph, &mut state, &mut stack, &mut order);
    }
    order
}

fn dump_function(func: &mita::vm::value::FuncObject) {
    println!("; function {}", func.name);
    for (pc, inst) in func.bytecode.iter().enumerate() {
        println!(
            "{:>4}: {}",
            pc,
            mita::vm::isa::disasm(*inst, pc, &func.const_pool)
        );
    }
    for value in &func.const_pool {
        if let mita::vm::value::Value::Closure(closure) = value {
            dump_function(&closure.func);
        }
    }
}

fn load_embedded_stdlib(
    vm: &mut mita::vm::VM,
    macros: mita::compiler::SharedMacros,
) {
    for (file, source) in mita::stdlib::SOURCES {
        run_source_with_output(vm, source, macros.clone(), false, file, false);
    }
}

fn run_source(
    vm: &mut mita::vm::VM,
    content: &str,
    macros: mita::compiler::SharedMacros,
    dump_bytecode: bool,
    file: &str,
) {
    run_source_with_output(vm, content, macros, dump_bytecode, file, true);
}

fn run_source_with_output(
    vm: &mut mita::vm::VM,
    content: &str,
    macros: mita::compiler::SharedMacros,
    dump_bytecode: bool,
    file: &str,
    print_result: bool,
) {
    let mut parser = mita::Parser::new(content);
    let mut exprs = Vec::new();
    loop {
        match parser.skip_space() {
            '\n' => continue,
            '\0' => break,
            _ => {}
        }
        exprs.push(parser.list());
    }
    let (func, globals) =
        mita::compiler::Compiler::compile_toplevel_shared_named(&exprs, macros, file);
    if dump_bytecode {
        dump_function(&func);
    }
    for (name, val) in globals {
        vm.define_global(&name, val);
    }
    let closure = std::rc::Rc::new(mita::vm::value::Closure {
        func: std::rc::Rc::new(func),
        upvalues: Vec::new(),
    });
    let result = vm.run_top(closure);
    if print_result {
        println!("{}", result);
    }
}

thread_local! {
    static SUPPRESS_EXPECTED_PANIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn catch_suppressed<F, R>(f: F) -> std::thread::Result<R>
where
    F: FnOnce() -> R,
{
    SUPPRESS_EXPECTED_PANIC.with(|flag| flag.set(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    SUPPRESS_EXPECTED_PANIC.with(|flag| flag.set(false));
    result
}

fn report_error(payload: Box<dyn std::any::Any + Send>, vm: &mut mita::vm::VM) -> bool {
    if let Some(err) = payload.downcast_ref::<mita::Error>() {
        eprintln!("{}", err.0);
        vm.reset_after_error();
        true
    } else if let Some(err) = payload.downcast_ref::<mita::vm::RuntimeError>() {
        eprintln!("{}: {}", err.kind, err.message);
        vm.reset_after_error();
        true
    } else if payload.downcast_ref::<mita::vm::MitaRaise>().is_some() {
        match mita::vm::error::take_raise_value() {
            Some(value) => eprintln!("uncaught raise: {}", value),
            None => eprintln!("uncaught raise"),
        }
        eprintln!("{}", vm.stack_trace());
        vm.reset_after_error();
        true
    } else if let Some(message) = payload.downcast_ref::<&str>() {
        eprintln!("{}", message);
        vm.reset_after_error();
        true
    } else if let Some(message) = payload.downcast_ref::<String>() {
        eprintln!("{}", message);
        vm.reset_after_error();
        true
    } else if payload.downcast_ref::<mita::EOF>().is_some() {
        false
    } else {
        panic_any(payload);
    }
}

fn panic_any<T: std::any::Any + Send>(x: T) -> ! {
    std::panic::panic_any(x);
}
