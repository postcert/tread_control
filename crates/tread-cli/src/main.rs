//! Treadmill control CLI.

use std::io::{self, BufRead, Write};

use clap::{Parser, Subcommand};
use futures::StreamExt;
use log::info;
use tread_ble_trait::SAFETY_SPEED_LIMIT;
use tread_native::create_controller;
use tread_protocol::Notification;

#[derive(Parser)]
#[command(name = "tread-control")]
#[command(about = "BLE treadmill controller")]
struct Cli {
    /// Device ID (from tread-scan)
    #[arg(short, long)]
    device: String,

    /// Unlock full speed range (0.6-7.5 mph). Default is limited to 2.5 mph for safety.
    #[arg(long)]
    unlock_speed: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the belt
    Start,
    /// Stop the belt
    Stop,
    /// Set speed in MPH (limited to 2.5 mph unless --unlock-speed is used)
    Speed {
        /// Speed in mph (0.6-2.5, or 0.6-7.5 with --unlock-speed)
        mph: f32,
    },
    /// Interactive control mode
    Interactive,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let cli = Cli::parse();

    info!("Connecting to {}...", cli.device);

    let mut controller = create_controller().await?;
    controller.connect(&cli.device).await?;

    // Apply speed limit setting
    if cli.unlock_speed {
        controller.unlock_speed();
        println!("Connected! (Speed limit UNLOCKED - max 7.5 mph)");
    } else {
        println!("Connected! (Speed limited to {:.1} mph)", SAFETY_SPEED_LIMIT);
    }

    // Subscribe to notifications
    let mut notifications = controller.subscribe().await?;

    // Spawn notification handler
    let notification_handle = tokio::spawn(async move {
        while let Some(notification) = notifications.next().await {
            match &notification {
                Notification::SpeedUpdate(speed) => {
                    println!("Speed: {:.1} mph", speed.to_mph());
                }
                Notification::StateChange(state) => {
                    println!("State: {}", state);
                }
                Notification::StatusData { raw } => {
                    // Log raw bytes and attempt to decode known fields
                    let hex: String = raw.iter().map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join(" ");
                    let time_secs = if raw.len() > 4 { u16::from_le_bytes([raw[3], raw[4]]) } else { 0 };
                    let distance = if raw.len() > 6 { u16::from_le_bytes([raw[5], raw[6]]) } else { 0 };
                    let steps = if raw.len() > 9 { u16::from_le_bytes([raw[8], raw[9]]) } else { 0 };
                    let calories = if raw.len() > 11 { u16::from_le_bytes([raw[10], raw[11]]) } else { 0 };
                    println!("Status: time={}s dist={} steps={} cal={} | raw=[{}]",
                             time_secs, distance, steps, calories, hex);
                }
                Notification::ConfigInfo { min_speed, max_speed } => {
                    println!("Config: min={} max={}", min_speed, max_speed);
                }
                Notification::Heartbeat => {
                    // Silently ignore heartbeat spam
                }
                Notification::BeltStatus { running } => {
                    println!("Belt: {}", if *running { "moving" } else { "stopped" });
                }
                Notification::Unknown { cmd, data } => {
                    let hex: String = data.iter().map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join(" ");
                    println!("Unknown(0x{:02x}): [{}]", cmd, hex);
                }
            }
        }
    });

    let result = match cli.command {
        Commands::Start => {
            controller.start().await?;
            println!("Belt started!");
            Ok(())
        }
        Commands::Stop => {
            controller.stop().await?;
            println!("Belt stopped!");
            Ok(())
        }
        Commands::Speed { mph } => {
            controller.set_speed(mph).await?;
            println!("Speed set to {:.1} mph", mph);
            Ok(())
        }
        Commands::Interactive => interactive_mode(&mut controller).await,
    };

    // Clean up
    controller.stop().await.ok();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    controller.disconnect().await?;
    notification_handle.abort();

    result
}

async fn interactive_mode(
    controller: &mut tread_ble_trait::TreadmillController<tread_native::NativeClient>,
) -> anyhow::Result<()> {
    println!();
    println!("Interactive mode. Commands:");
    println!("  s     - start belt");
    println!("  x     - stop belt");
    println!("  +/-   - increase/decrease speed by 0.1 mph");
    println!("  0-9   - set speed (0.6 + digit * 0.1)");
    println!("  p     - poll status (time/distance/calories)");
    println!("  u     - toggle speed limit unlock");
    println!("  q     - quit");
    println!();

    let mut current_speed = 0.6_f32;
    let mut is_running = false;

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        let max_speed = controller.max_speed();
        let unlock_indicator = if controller.is_speed_limited() { "" } else { " UNLOCKED" };
        print!("[{:.1}/{:.1} mph{}] > ", current_speed, max_speed, unlock_indicator);
        stdout.flush()?;

        let mut line = String::new();
        stdin.lock().read_line(&mut line)?;
        let cmd = line.trim();

        match cmd {
            "q" => break,
            "u" => {
                if controller.is_speed_limited() {
                    controller.unlock_speed();
                    println!("⚠️  Speed limit UNLOCKED. Max speed now 7.5 mph. Be careful!");
                } else {
                    controller.lock_speed();
                    // Clamp current speed if above limit
                    if current_speed > SAFETY_SPEED_LIMIT {
                        current_speed = SAFETY_SPEED_LIMIT;
                        controller.set_speed(current_speed).await?;
                        println!("Speed limit enabled. Speed clamped to {:.1} mph.", SAFETY_SPEED_LIMIT);
                    } else {
                        println!("Speed limit enabled. Max speed now {:.1} mph.", SAFETY_SPEED_LIMIT);
                    }
                }
            }
            "s" => {
                controller.start().await?;
                is_running = true;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                if let Err(e) = controller.set_speed(current_speed).await {
                    println!("Error: {}", e);
                }
            }
            "x" => {
                controller.stop().await?;
                is_running = false;
            }
            "p" => {
                let state: u8 = if is_running { 2 } else { 0 };
                println!("Polling status (state={}, speed={:.1})...", state, current_speed);
                if let Err(e) = controller.poll_status_with(state, current_speed).await {
                    println!("Poll error: {}", e);
                }
                // Note: Status response requires completing 0x08 handshake (not yet implemented)
            }
            "+" => {
                let new_speed = (current_speed + 0.1).min(controller.max_speed());
                match controller.set_speed(new_speed).await {
                    Ok(()) => current_speed = new_speed,
                    Err(e) => println!("Error: {}", e),
                }
            }
            "-" => {
                current_speed = (current_speed - 0.1).max(0.6);
                controller.set_speed(current_speed).await?;
            }
            digit if digit.len() == 1 && digit.chars().next().unwrap().is_ascii_digit() => {
                let d: u32 = digit.parse()?;
                let new_speed = (0.6 + d as f32 * 0.1).min(controller.max_speed()).max(0.6);
                match controller.set_speed(new_speed).await {
                    Ok(()) => current_speed = new_speed,
                    Err(e) => println!("Error: {}", e),
                }
            }
            "" => {}
            _ => {
                println!("Unknown command: {}", cmd);
            }
        }

        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }

    Ok(())
}
