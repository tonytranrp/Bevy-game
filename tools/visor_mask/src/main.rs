//! Writes `assets/Body/textures/Image_0_visor_mask.png` from `assets/Body/textures/Image_0.jpg`
//! (see the crate doc in `lib.rs` and `tools/visor_mask/README.md`).
//!
//! ```text
//! cargo run -p visor_mask                      # regenerate with the default thresholds
//! cargo run -p visor_mask -- --check           # only compare with the committed file (exit 1 if different)
//! cargo run -p visor_mask -- --red 0.15 0.30 --bright 0.45 0.70 --max-hole 256
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use visor_mask::{Params, build_mask, paths, stats};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("visor_mask: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut params = Params::default();
    let mut check = false;
    let mut args = std::env::args().skip(1);
    let number = |value: Option<String>, flag: &str| -> Result<f32, String> {
        value
            .and_then(|text| text.parse().ok())
            .ok_or_else(|| format!("{flag} needs numbers"))
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" => check = true,
            "--red" => {
                params.red_lo = number(args.next(), "--red")?;
                params.red_hi = number(args.next(), "--red")?;
            }
            "--bright" => {
                params.bright_lo = number(args.next(), "--bright")?;
                params.bright_hi = number(args.next(), "--bright")?;
            }
            "--max-hole" => {
                params.max_hole_texels = args
                    .next()
                    .and_then(|text| text.parse().ok())
                    .ok_or("--max-hole needs a whole number")?;
            }
            other => return Err(format!("unknown argument {other:?} (see the doc at the top of main.rs)")),
        }
    }
    params.validate().map_err(|error| error.to_string())?;

    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let source = assets.join(paths::SOURCE);
    let target = assets.join(paths::MASK);
    let texture = image::open(&source)
        .map_err(|error| format!("cannot read {}: {error}", source.display()))?
        .to_rgb8();
    let mask = build_mask(&texture, &params);
    let numbers = stats(&mask);
    let total = f64::from(mask.width()) * f64::from(mask.height());
    println!("params: {params:?}");
    println!(
        "mask {}x{}: {} texels > 0, {} texels > 0.5, weight sum {:.0} texels ({:.3} % of the texture)",
        mask.width(),
        mask.height(),
        numbers.nonzero,
        numbers.above_half,
        numbers.weight_sum,
        100.0 * numbers.weight_sum / total
    );

    if check {
        let committed = image::open(&target)
            .map_err(|error| format!("cannot read {}: {error}", target.display()))?
            .to_luma8();
        return Ok(if committed == mask {
            println!("{} is up to date", paths::MASK);
            ExitCode::SUCCESS
        } else {
            println!("{} differs from the regenerated mask: run `cargo run -p visor_mask`", paths::MASK);
            ExitCode::FAILURE
        });
    }
    mask.save(&target).map_err(|error| format!("cannot write {}: {error}", target.display()))?;
    println!("wrote {}", target.display());
    Ok(ExitCode::SUCCESS)
}
