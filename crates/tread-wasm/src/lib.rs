//! WASM Web Bluetooth implementation for the treadmill controller.

use std::cell::RefCell;
use std::rc::Rc;

use gloo_timers::future::TimeoutFuture;
use js_sys::{Array, Object, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Bluetooth, BluetoothDevice, BluetoothRemoteGattCharacteristic, BluetoothRemoteGattServer,
    BluetoothRemoteGattService, RequestDeviceOptions,
};

use tread_protocol::{commands::init_sequence, Command, Notification, Speed, uuids};

/// Default safety speed limit in MPH.
const SAFETY_SPEED_LIMIT: f32 = 2.5;

/// Stored subscription state for proper cleanup.
struct NotificationSubscription {
    closure: Closure<dyn FnMut(web_sys::Event)>,
    characteristic: BluetoothRemoteGattCharacteristic,
}

/// Log to browser console.
macro_rules! console_log {
    ($($t:tt)*) => {
        web_sys::console::log_1(&format!($($t)*).into())
    };
}

/// JavaScript-friendly API wrapper for the treadmill controller.
#[wasm_bindgen]
pub struct TreadmillApi {
    device: Rc<RefCell<Option<BluetoothDevice>>>,
    server: Rc<RefCell<Option<BluetoothRemoteGattServer>>>,
    write_char: Rc<RefCell<Option<BluetoothRemoteGattCharacteristic>>>,
    notify_char: Rc<RefCell<Option<BluetoothRemoteGattCharacteristic>>>,
    subscription: Rc<RefCell<Option<NotificationSubscription>>>,
    speed_limit_enabled: Rc<RefCell<bool>>,
}

#[wasm_bindgen]
impl TreadmillApi {
    /// Create a new TreadmillApi instance.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        console_error_panic_hook::set_once();
        console_log!("TreadmillApi initialized");
        Self {
            device: Rc::new(RefCell::new(None)),
            server: Rc::new(RefCell::new(None)),
            write_char: Rc::new(RefCell::new(None)),
            notify_char: Rc::new(RefCell::new(None)),
            subscription: Rc::new(RefCell::new(None)),
            speed_limit_enabled: Rc::new(RefCell::new(true)),
        }
    }

    /// Request a device via browser dialog. Returns device ID.
    #[wasm_bindgen]
    pub async fn request_device(&self) -> Result<String, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("No window"))?;
        let navigator = window.navigator();
        let bluetooth: Bluetooth = navigator
            .bluetooth()
            .ok_or_else(|| JsValue::from_str("Bluetooth not available"))?;

        // Build options - filter by name prefix since device doesn't advertise service UUID
        let options = RequestDeviceOptions::new();

        // Filter by device name prefix
        let filter = Object::new();
        Reflect::set(&filter, &JsValue::from_str("namePrefix"), &JsValue::from_str("Esang"))?;

        let filters = Array::new();
        filters.push(&filter);
        options.set_filters(&filters);

        // Request access to our service
        let optional_services = Array::new();
        optional_services.push(&JsValue::from_str(uuids::SERVICE));
        options.set_optional_services(&optional_services);

        // Request device
        let promise = bluetooth.request_device(&options);
        let device: BluetoothDevice = JsFuture::from(promise).await?.dyn_into()?;

        let device_id = device.id();
        console_log!("Device selected: {}", device_id);

        *self.device.borrow_mut() = Some(device);

        Ok(device_id)
    }

    /// Connect to the previously requested device.
    #[wasm_bindgen]
    pub async fn connect(&self) -> Result<(), JsValue> {
        let device = self
            .device
            .borrow()
            .as_ref()
            .ok_or_else(|| JsValue::from_str("No device selected"))?
            .clone();

        // Connect to GATT server
        let gatt = device
            .gatt()
            .ok_or_else(|| JsValue::from_str("No GATT server"))?;
        let server: BluetoothRemoteGattServer = JsFuture::from(gatt.connect()).await?.dyn_into()?;

        console_log!("Connected to GATT server");

        // Get service
        let service: BluetoothRemoteGattService =
            JsFuture::from(server.get_primary_service_with_str(uuids::SERVICE))
                .await?
                .dyn_into()?;

        console_log!("Got service");

        // Get characteristics
        let write_char: BluetoothRemoteGattCharacteristic =
            JsFuture::from(service.get_characteristic_with_str(uuids::WRITE_CHAR))
                .await?
                .dyn_into()?;

        let notify_char: BluetoothRemoteGattCharacteristic =
            JsFuture::from(service.get_characteristic_with_str(uuids::NOTIFY_CHAR))
                .await?
                .dyn_into()?;

        console_log!("Got characteristics");

        *self.server.borrow_mut() = Some(server);
        *self.write_char.borrow_mut() = Some(write_char);
        *self.notify_char.borrow_mut() = Some(notify_char);

        // Run init sequence
        self.initialize().await?;

        console_log!("Initialization complete");

        Ok(())
    }

    /// Run the initialization sequence.
    async fn initialize(&self) -> Result<(), JsValue> {
        for cmd in init_sequence() {
            self.send_command_internal(cmd).await?;
            TimeoutFuture::new(100).await;
        }
        Ok(())
    }

    /// Send a command to the treadmill.
    async fn send_command_internal(&self, cmd: Command) -> Result<(), JsValue> {
        let write_char = self
            .write_char
            .borrow()
            .as_ref()
            .ok_or_else(|| JsValue::from_str("Not connected"))?
            .clone();

        let data = cmd.encode();
        let array = Uint8Array::from(data.as_slice());

        JsFuture::from(write_char.write_value_without_response_with_buffer_source(&array)?).await?;

        Ok(())
    }

    /// Disconnect from the device.
    #[wasm_bindgen]
    pub fn disconnect(&self) {
        // Clean up notification subscription first
        if let Some(sub) = self.subscription.borrow_mut().take() {
            let _ = sub.characteristic.remove_event_listener_with_callback(
                "characteristicvaluechanged",
                sub.closure.as_ref().unchecked_ref(),
            );
            console_log!("Notification subscription cleaned up");
            // Closure is now dropped properly instead of being forgotten
        }

        if let Some(server) = self.server.borrow().as_ref() {
            server.disconnect();
        }
        *self.server.borrow_mut() = None;
        *self.write_char.borrow_mut() = None;
        *self.notify_char.borrow_mut() = None;
        console_log!("Disconnected");
    }

    /// Check if connected.
    #[wasm_bindgen]
    pub fn is_connected(&self) -> bool {
        self.server
            .borrow()
            .as_ref()
            .map(|s| s.connected())
            .unwrap_or(false)
    }

    /// Unlock speed limit to allow speeds up to 7.5 mph.
    #[wasm_bindgen]
    pub fn unlock_speed(&self) {
        *self.speed_limit_enabled.borrow_mut() = false;
        console_log!("Speed limit UNLOCKED - max 7.5 mph");
    }

    /// Enable speed limit (max 2.5 mph).
    #[wasm_bindgen]
    pub fn lock_speed(&self) {
        *self.speed_limit_enabled.borrow_mut() = true;
        console_log!("Speed limit enabled - max {:.1} mph", SAFETY_SPEED_LIMIT);
    }

    /// Check if speed limit is enabled.
    #[wasm_bindgen]
    pub fn is_speed_limited(&self) -> bool {
        *self.speed_limit_enabled.borrow()
    }

    /// Get the current maximum allowed speed.
    #[wasm_bindgen]
    pub fn max_speed(&self) -> f32 {
        if *self.speed_limit_enabled.borrow() {
            SAFETY_SPEED_LIMIT
        } else {
            7.5
        }
    }

    /// Start the belt.
    #[wasm_bindgen]
    pub async fn start(&self) -> Result<(), JsValue> {
        self.send_command_internal(Command::Start).await?;
        console_log!("Start command sent");
        Ok(())
    }

    /// Stop the belt.
    #[wasm_bindgen]
    pub async fn stop(&self) -> Result<(), JsValue> {
        self.send_command_internal(Command::Stop).await?;
        console_log!("Stop command sent");
        Ok(())
    }

    /// Set speed in MPH (0.6-2.5 with limit, 0.6-7.5 unlocked).
    #[wasm_bindgen]
    pub async fn set_speed(&self, mph: f32) -> Result<(), JsValue> {
        if *self.speed_limit_enabled.borrow() && mph > SAFETY_SPEED_LIMIT {
            return Err(JsValue::from_str(&format!(
                "Speed {:.1} mph exceeds safety limit ({:.1} mph). Unlock speed limit to allow higher speeds.",
                mph, SAFETY_SPEED_LIMIT
            )));
        }
        let speed =
            Speed::from_mph(mph).map_err(|e| JsValue::from_str(&format!("{}", e)))?;
        self.send_command_internal(Command::SetSpeed(speed)).await?;
        console_log!("Speed set to {:.1} mph", mph);
        Ok(())
    }

    /// Subscribe to notifications with a JavaScript callback.
    ///
    /// The callback receives a string representation of the notification.
    /// Call `unsubscribe()` or `disconnect()` to clean up.
    #[wasm_bindgen]
    pub async fn subscribe(&self, callback: js_sys::Function) -> Result<(), JsValue> {
        // Clean up any existing subscription first
        if let Some(sub) = self.subscription.borrow_mut().take() {
            let _ = sub.characteristic.remove_event_listener_with_callback(
                "characteristicvaluechanged",
                sub.closure.as_ref().unchecked_ref(),
            );
        }

        let notify_char = self
            .notify_char
            .borrow()
            .as_ref()
            .ok_or_else(|| JsValue::from_str("Not connected"))?
            .clone();

        // Start notifications
        JsFuture::from(notify_char.start_notifications()).await?;

        // Set up event listener
        let closure: Closure<dyn FnMut(web_sys::Event)> =
            Closure::wrap(Box::new(move |event: web_sys::Event| {
                let target = match event.target() {
                    Some(t) => t,
                    None => return,
                };
                let char: BluetoothRemoteGattCharacteristic = match target.dyn_into() {
                    Ok(c) => c,
                    Err(_) => return,
                };
                if let Some(value) = char.value() {
                    let buffer = value.buffer();
                    let data: Vec<u8> = Uint8Array::new(&buffer).to_vec();
                    if let Ok(notification) = Notification::parse(&data) {
                        let js_notification = match &notification {
                            Notification::SpeedUpdate(speed) => {
                                JsValue::from_str(&format!("speed:{:.1}", speed.to_mph()))
                            }
                            Notification::StateChange(state) => {
                                JsValue::from_str(&format!("state:{}", state))
                            }
                            _ => JsValue::from_str(&format!("{:?}", notification)),
                        };
                        let _ = callback.call1(&JsValue::NULL, &js_notification);
                    }
                }
            }));

        notify_char.add_event_listener_with_callback(
            "characteristicvaluechanged",
            closure.as_ref().unchecked_ref(),
        )?;

        // Store subscription for cleanup instead of forgetting
        *self.subscription.borrow_mut() = Some(NotificationSubscription {
            closure,
            characteristic: notify_char,
        });

        console_log!("Subscribed to notifications");

        Ok(())
    }

    /// Unsubscribe from notifications.
    #[wasm_bindgen]
    pub fn unsubscribe(&self) {
        if let Some(sub) = self.subscription.borrow_mut().take() {
            let _ = sub.characteristic.remove_event_listener_with_callback(
                "characteristicvaluechanged",
                sub.closure.as_ref().unchecked_ref(),
            );
            console_log!("Unsubscribed from notifications");
        }
    }
}

impl Default for TreadmillApi {
    fn default() -> Self {
        Self::new()
    }
}
