use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use verstecken_core::{
    EncodeRequest, Fidelity, HEADER_LEN, MAX_SIDE, MIN_SIDE, Theme, decode, encode, encode_png_rgb,
    inspect, plan_canvas, plan_fixed_side, render_cover, sanitize_file_name,
};

#[derive(Parser)]
#[command(
    name = "verstecken",
    version,
    about = "Hide any file inside iridescent procedural artwork — Lumen Bloom.",
    long_about = "Verstecken seals a file into the low bits of a procedurally painted Lumen Bloom PNG.\n\
Without a password the payload is checksummed; with a password it is encrypted with\n\
XChaCha20-Poly1305 using an Argon2id-derived key. Only lossless PNG copies can be revealed."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Hide a file inside a new Lumen Bloom PNG.
    #[command(alias = "hide")]
    Encode(EncodeArgs),
    /// Reveal the file hidden inside a Verstecken PNG.
    #[command(alias = "reveal")]
    Decode(DecodeArgs),
    /// Read the Verstecken header of a PNG without a password.
    Inspect(InspectArgs),
    /// Paint a cover artwork without hiding anything.
    Preview(PreviewArgs),
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ThemeArg {
    Nocturne,
    Aurora,
    Ember,
    Tide,
}

impl From<ThemeArg> for Theme {
    fn from(value: ThemeArg) -> Self {
        match value {
            ThemeArg::Nocturne => Theme::Nocturne,
            ThemeArg::Aurora => Theme::Aurora,
            ThemeArg::Ember => Theme::Ember,
            ThemeArg::Tide => Theme::Tide,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum FidelityArg {
    /// 1 bit per channel: most faithful artwork, smallest capacity.
    Gallery,
    /// 2 bits per channel: visually indistinguishable, recommended.
    Balanced,
    /// 3 bits per channel: highest capacity, slightly softer texture.
    Compact,
}

impl From<FidelityArg> for Fidelity {
    fn from(value: FidelityArg) -> Self {
        match value {
            FidelityArg::Gallery => Fidelity::Gallery,
            FidelityArg::Balanced => Fidelity::Balanced,
            FidelityArg::Compact => Fidelity::Compact,
        }
    }
}

#[derive(Args)]
struct EncodeArgs {
    /// File to hide (any type, including empty files).
    input: PathBuf,
    /// Output PNG path. Defaults to <input>-verstecken.png beside the current directory.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Password used to encrypt the hidden file. Prefer VERSTECKEN_PASSWORD to avoid shell history.
    #[arg(long, env = "VERSTECKEN_PASSWORD", hide_env_values = true)]
    password: Option<String>,
    /// Artwork palette.
    #[arg(long, value_enum, default_value_t = ThemeArg::Nocturne)]
    theme: ThemeArg,
    /// Embedding fidelity preset. Mutually exclusive with --bits.
    #[arg(long, value_enum, conflicts_with = "bits")]
    fidelity: Option<FidelityArg>,
    /// Explicit bits per channel (1, 2 or 3). Mutually exclusive with --fidelity.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=3))]
    bits: Option<u8>,
    /// Fixed square canvas side in pixels (768..=3072, multiple of 64). Defaults to auto.
    #[arg(long)]
    size: Option<u32>,
    /// Overwrite an existing output file.
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct DecodeArgs {
    /// Verstecken PNG to reveal.
    image: PathBuf,
    /// Output file or directory. Defaults to the stored file name in the current directory.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Password for an encrypted payload. Prefer VERSTECKEN_PASSWORD to avoid shell history.
    #[arg(long, env = "VERSTECKEN_PASSWORD", hide_env_values = true)]
    password: Option<String>,
    /// Overwrite an existing output file.
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct InspectArgs {
    /// Verstecken PNG to inspect.
    image: PathBuf,
}

#[derive(Args)]
struct PreviewArgs {
    /// Output PNG path.
    output: PathBuf,
    #[arg(long, value_enum, default_value_t = ThemeArg::Nocturne)]
    theme: ThemeArg,
    /// Square side in pixels (768..=3072, multiple of 64).
    #[arg(long, default_value_t = 1024)]
    size: u32,
    #[arg(long)]
    force: bool,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    match Cli::parse().command {
        Command::Encode(args) => cmd_encode(args),
        Command::Decode(args) => cmd_decode(args),
        Command::Inspect(args) => cmd_inspect(args),
        Command::Preview(args) => cmd_preview(args),
    }
}

fn human_bytes(bytes: usize) -> String {
    const KIB: f64 = 1024.0;
    let value = bytes as f64;
    if value < KIB {
        format!("{bytes} B")
    } else if value < KIB * KIB {
        format!("{:.1} KiB", value / KIB)
    } else {
        format!("{:.2} MiB", value / (KIB * KIB))
    }
}

fn output_dir_hint(output: Option<&PathBuf>) -> bool {
    match output {
        Some(p) => {
            p.is_dir()
                || p.to_string_lossy().ends_with(['/', '\\'])
                || (p.extension().is_none() && !p.exists())
        }
        None => false,
    }
}

fn ensure_can_write(path: &Path, force: bool) -> Result<()> {
    if path.exists() && !force {
        bail!(
            "output already exists: {} (pass --force to overwrite)",
            path.display()
        );
    }
    Ok(())
}

fn cmd_encode(args: EncodeArgs) -> Result<()> {
    let payload = std::fs::read(&args.input)
        .with_context(|| format!("failed to read {}", args.input.display()))?;
    let raw_name = args
        .input
        .file_name()
        .and_then(|n| n.to_str())
        .context("input path has no valid UTF-8 file name")?;
    let file_name = sanitize_file_name(raw_name)?;

    let fidelity = args
        .fidelity
        .map(Fidelity::from)
        .unwrap_or(Fidelity::Balanced);
    let bits = args.bits.unwrap_or_else(|| fidelity.bits());
    let password = args.password.unwrap_or_default();
    let theme: Theme = args.theme.into();

    // Fail before allocating/encrypting when the payload cannot fit.
    let plan = match args.size {
        Some(side) => {
            let minimal = plan_canvas(&file_name, payload.len(), !password.is_empty(), bits)?;
            plan_fixed_side(minimal.stream_bytes, bits, side)?
        }
        None => plan_canvas(&file_name, payload.len(), !password.is_empty(), bits)?,
    };

    let output = args.output.unwrap_or_else(|| {
        let stem = args
            .input
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("hidden");
        PathBuf::from(format!("{stem}-verstecken.png"))
    });
    ensure_can_write(&output, args.force)?;

    let art = encode(EncodeRequest {
        payload: &payload,
        file_name: &file_name,
        password: &password,
        bits,
        theme,
        side: args.size,
    })?;
    std::fs::write(&output, &art.png)
        .with_context(|| format!("failed to write {}", output.display()))?;

    println!("sealed {}", art.payload_name);
    println!(
        "  artwork    {}x{} · {} · {} bit(s)/channel",
        art.width,
        art.height,
        art.theme.name(),
        art.bits
    );
    println!(
        "  payload    {} raw (stream uses {} of {} capacity, {:.1}%)",
        human_bytes(art.payload_bytes),
        human_bytes(art.capacity_used_bytes),
        human_bytes(art.capacity_bytes),
        art.capacity_used_bytes as f64 / art.capacity_bytes as f64 * 100.0
    );
    println!(
        "  security   {}",
        if art.encrypted {
            "XChaCha20-Poly1305 + Argon2id"
        } else {
            "no password (checksummed only, NOT encrypted)"
        }
    );
    if art.width != plan.side {
        println!("  note       canvas was rounded up to {} px", art.width);
    }
    println!(
        "  wrote      {} ({}) in {:.0} ms",
        output.display(),
        human_bytes(art.png.len()),
        art.elapsed_ms
    );
    Ok(())
}

fn cmd_decode(args: DecodeArgs) -> Result<()> {
    let png = std::fs::read(&args.image)
        .with_context(|| format!("failed to read {}", args.image.display()))?;
    let password = args.password.unwrap_or_default();
    let decoded = decode(&png, &password)?;

    let output = if output_dir_hint(args.output.as_ref()) {
        let dir = args.output.unwrap_or_else(|| PathBuf::from("."));
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("failed to create {}", dir.display()))?;
        dir.join(&decoded.name)
    } else {
        args.output.unwrap_or_else(|| PathBuf::from(&decoded.name))
    };
    ensure_can_write(&output, args.force)?;

    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    std::fs::write(&output, &decoded.data)
        .with_context(|| format!("failed to write {}", output.display()))?;

    println!("revealed {}", decoded.name);
    println!(
        "  artwork    {}x{} · {} · {} bit(s)/channel · {}",
        decoded.width,
        decoded.height,
        decoded.theme.name(),
        decoded.bits,
        if decoded.encrypted {
            "encrypted"
        } else {
            "not encrypted"
        }
    );
    println!(
        "  payload    {} ({} of {} capacity used)",
        human_bytes(decoded.payload_bytes),
        human_bytes(decoded.stream_bytes),
        human_bytes(decoded.capacity_bytes)
    );
    println!(
        "  wrote      {} in {:.0} ms",
        output.display(),
        decoded.elapsed_ms
    );
    Ok(())
}

fn cmd_inspect(args: InspectArgs) -> Result<()> {
    let png = std::fs::read(&args.image)
        .with_context(|| format!("failed to read {}", args.image.display()))?;
    let info = inspect(&png)?;
    let header = info.header;
    println!("Verstecken carrier · {}", args.image.display());
    println!(
        "  format     v{} ({})",
        header.version,
        verstecken_core::VERSION
    );
    println!(
        "  artwork    {}x{} · {} · {} bit(s)/channel",
        info.width,
        info.height,
        header.theme.name(),
        header.bits
    );
    println!(
        "  security   {}",
        if header.encrypted {
            "encrypted (password required; header is authenticated)"
        } else {
            "not encrypted (checksum verified only on decode)"
        }
    );
    println!(
        "  stream     {} of {} capacity ({:.1}%) · blob {} bytes + {} header bytes",
        info.stream_bytes(),
        human_bytes(info.capacity_bytes),
        info.fill_ratio() * 100.0,
        header.blob_len,
        HEADER_LEN
    );
    println!("  canvas     {}..={} px valid, step 64", MIN_SIDE, MAX_SIDE);
    Ok(())
}

fn cmd_preview(args: PreviewArgs) -> Result<()> {
    if !(MIN_SIDE..=MAX_SIDE).contains(&args.size) || !args.size.is_multiple_of(64) {
        bail!("--size must be between {MIN_SIDE} and {MAX_SIDE} and a multiple of 64");
    }
    ensure_can_write(&args.output, args.force)?;
    let theme: Theme = args.theme.into();
    let started = std::time::Instant::now();
    let rgb = render_cover(theme, args.size, args.size);
    let png = encode_png_rgb(&rgb, args.size, args.size)?;
    std::fs::write(&args.output, &png)
        .with_context(|| format!("failed to write {}", args.output.display()))?;
    println!(
        "painted {}x{} · {} -> {} ({}) in {:.0} ms",
        args.size,
        args.size,
        theme.name(),
        args.output.display(),
        human_bytes(png.len()),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
