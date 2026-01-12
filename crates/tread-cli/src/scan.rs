//! BLE device scanner CLI.

use clap::Parser;
use log::info;
use tread_ble_trait::TreadmillScanner;
use tread_native::create_scanner;

#[derive(Parser)]
#[command(name = "tread-scan")]
#[command(about = "Scan for BLE treadmill devices")]
struct Cli {
    /// Scan duration in seconds
    #[arg(short, long, default_value = "10")]
    duration: u32,

    /// Show all BLE devices, not just treadmills
    #[arg(short, long)]
    all: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let cli = Cli::parse();

    info!("Scanning for BLE devices for {} seconds...", cli.duration);
    println!();

    let scanner = create_scanner().await?;

    let devices = if cli.all {
        scanner.scan_all(cli.duration).await?
    } else {
        scanner.scan(cli.duration).await?
    };

    if devices.is_empty() {
        println!("No devices found.");
        if !cli.all {
            println!("Try with --all to see all BLE devices.");
        }
    } else {
        println!("{:<40} {:<30} {:>6}", "ID", "Name", "RSSI");
        println!("{}", "-".repeat(80));

        for device in devices {
            let name = device.name.unwrap_or_else(|| "Unknown".to_string());
            let rssi = device
                .rssi
                .map(|r| format!("{}", r))
                .unwrap_or_else(|| "-".to_string());

            // Highlight likely treadmills
            let prefix = if name.to_lowercase().contains("tread")
                || name.to_lowercase().contains("walk")
                || name.to_lowercase().contains("pad")
                || name.to_lowercase().contains("fitness")
            {
                ">>> "
            } else {
                "    "
            };

            println!("{}{:<40} {:<30} {:>6}", prefix, device.id, name, rssi);
        }
    }

    println!();
    println!("Use the device ID with: tread-control --device <ID> start");

    Ok(())
}
