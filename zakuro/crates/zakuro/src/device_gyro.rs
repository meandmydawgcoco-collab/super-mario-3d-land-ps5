//! the computer's own gyroscope, a handheld PC's like the ROG Ally's, turning the console for games that aim by it
//!
//! read through Windows' sensors on a thread of its own, which averages what it reads between frames so a quick
//! flick isn't missed. the turn is taken round the way gravity points, so it's a turn however the handheld's held

use std::sync::{Arc, Mutex};

/// turning slower than this, in degrees a second, is the sensor's own drift and reads as still.
/// an ROG Ally X's reads about 0.06 to 0.18 lying still, so just above that
const STILL: f64 = 0.2;

/// what the thread has added up since the last frame took it: right and up in degrees a second, and how many readings
type Sums = Arc<Mutex<([f64; 2], u32)>>;

pub struct DeviceGyro {
    sums: Option<Sums>,
}

impl DeviceGyro {
    /// starts reading the gyroscope, or says once there's none and reads as still from then on
    pub fn open() -> DeviceGyro {
        let sums: Sums = Arc::new(Mutex::new(([0.0; 2], 0)));
        match imp::start(sums.clone()) {
            Ok(()) => {
                log::info!("aiming with the computer's gyroscope");
                DeviceGyro { sums: Some(sums) }
            }
            Err(why) => {
                log::warn!("no gyroscope to aim with, {why}");
                DeviceGyro { sums: None }
            }
        }
    }

    /// how fast the computer's turned right and up since the last call, in radians a second
    pub fn take_turn(&mut self) -> [f32; 2] {
        let Some(sums) = &self.sums else { return [0.0; 2] };
        let Ok(mut sums) = sums.lock() else { return [0.0; 2] };
        let ([right, up], count) = std::mem::take(&mut *sums);
        if count == 0 {
            return [0.0; 2];
        }
        [(right / count as f64).to_radians() as f32, (up / count as f64).to_radians() as f32]
    }
}

/// right and up from a reading in degrees a second, about the device's x (across the screen), y (up it) and
/// z (out of it), w/ gravity as the accelerometer has it, in g, pointing down
fn turn(rate: [f64; 3], gravity: Option<[f64; 3]>) -> [f64; 2] {
    // upright's opposite gravity, or up the screen when there's no accelerometer
    let up = gravity
        .map(|[x, y, z]| [-x, -y, -z])
        .and_then(|up| {
            let length = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
            (length > 0.3).then(|| up.map(|v| v / length))
        })
        .unwrap_or([0.0, 1.0, 0.0]);
    // the turn round upright and the tip across the screen, the signs as Face Raiders on an ROG Ally X wants them
    let round = rate[0] * up[0] + rate[1] * up[1] + rate[2] * up[2];
    let still = |v: f64| if v.abs() < STILL { 0.0 } else { v };
    [-still(round), -still(rate[0])]
}

#[cfg(windows)]
mod imp {
    use super::{turn, Sums};
    use windows::Devices::Sensors::{Accelerometer, Gyrometer};

    pub fn start(sums: Sums) -> Result<(), String> {
        let (ready, opened) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("gyroscope".into())
            .spawn(move || {
                let gyro = match Gyrometer::GetDefault() {
                    Ok(gyro) => gyro,
                    Err(error) => {
                        let _ = ready.send(Err(format!("Windows has none ({error})")));
                        return;
                    }
                };
                let fastest = gyro.MinimumReportInterval().unwrap_or(10).max(4);
                let _ = gyro.SetReportInterval(fastest);
                let accel = Accelerometer::GetDefault().ok();
                if let Some(accel) = &accel {
                    let _ = accel.SetReportInterval(accel.MinimumReportInterval().unwrap_or(10).max(4));
                }
                let _ = ready.send(Ok(()));
                let mut moved = false;
                loop {
                    if let Ok(reading) = gyro.GetCurrentReading() {
                        let rate = [
                            reading.AngularVelocityX().unwrap_or(0.0),
                            reading.AngularVelocityY().unwrap_or(0.0),
                            reading.AngularVelocityZ().unwrap_or(0.0),
                        ];
                        let gravity = accel.as_ref().and_then(|accel| accel.GetCurrentReading().ok()).and_then(|reading| {
                            Some([reading.AccelerationX().ok()?, reading.AccelerationY().ok()?, reading.AccelerationZ().ok()?])
                        });
                        let [right, up] = turn(rate, gravity);
                        if !moved && (right != 0.0 || up != 0.0) {
                            moved = true;
                            log::info!(
                                "the gyroscope sees the handheld turn, {right:.1} right and {up:.1} up a second, from {rate:.1?} w/ gravity {gravity:.2?}"
                            );
                        }
                        if let Ok(mut sums) = sums.lock() {
                            sums.0[0] += right;
                            sums.0[1] += up;
                            sums.1 += 1;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            })
            .map_err(|error| error.to_string())?;
        opened.recv().map_err(|error| error.to_string())?
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Sums;

    pub fn start(_sums: Sums) -> Result<(), String> {
        Err("reading one is only done on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// held upright, turning round the screen's up axis turns, the other way round from the sensor's sign
    #[test]
    fn held_upright_a_turn_round_the_screen_turns() {
        let [right, up] = turn([0.0, 90.0, 0.0], Some([0.0, -1.0, 0.0]));
        assert_eq!((right, up), (-90.0, 0.0));
    }

    /// tipped back like a handheld's held, the same turn of the body splits across the device's axes and still reads whole
    #[test]
    fn tipped_back_a_body_turn_still_reads_whole() {
        let tip = 45f64.to_radians();
        let (sin, cos) = tip.sin_cos();
        // gravity half down the screen and half into it, a turn about upright shows on both y and z
        let [right, _] = turn([0.0, 90.0 * cos, 90.0 * sin], Some([0.0, -cos, -sin]));
        assert!((right + 90.0).abs() < 1e-6, "{right}");
    }

    /// a sensor's drift doesn't turn anything
    #[test]
    fn drift_reads_as_still() {
        assert_eq!(turn([0.1, -0.15, 0.05], Some([0.0, -1.0, 0.0])), [0.0, 0.0]);
    }
}
