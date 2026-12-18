use super::etw;
use crate::{error::Result, models::Sample, system::elevation, utils::time::now};
use std::{
    io::{BufRead, BufReader, Write},
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
    time::Duration,
};
type Message = std::result::Result<Sample, String>;
pub fn helper(parent: u32, owner: Option<&str>) -> Result<()> {
    let mut pipe = elevation::connect(parent, owner)?;
    loop {
        let control = pipe.try_clone()?;
        let result = capture(parent, control, |sample| {
            writeln!(pipe, "{}", serde_json::to_string(&Ok::<_, String>(sample))?)?;
            Ok(())
        });
        if let Err(e) = result {
            writeln!(
                pipe,
                "{}",
                serde_json::to_string(&Err::<Sample, _>(e.to_string()))?
            )?;
            // Task Scheduler can still be returning our PID. Keep the peer
            // identifiable until the reader gets the error and closes its end.
            for _ in 0..250 {
                if stop_requested(&pipe) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            return Ok(());
        }
        // capture peeks at the stop byte so it can drain the ETW tail first.
        // Consume that byte before waiting for the next command.
        let mut command = [0];
        if std::io::Read::read_exact(&mut pipe, &mut command).is_err() || command[0] != 1 {
            break;
        }
        // The trace has stopped and its partial tail has been sent. A new trace
        // starts only after the unelevated parent explicitly resumes it.
        let paused = Sample {
            t: -1,
            ..Default::default()
        };
        writeln!(pipe, "{}", serde_json::to_string(&Ok::<_, String>(paused))?)?;
        if std::io::Read::read_exact(&mut pipe, &mut command).is_err() || command[0] != 2 {
            break;
        }
    }
    Ok(())
}
fn capture(
    parent: u32,
    control: std::fs::File,
    mut send: impl FnMut(Sample) -> Result<()>,
) -> Result<()> {
    let queue = etw::Queue::default();
    let trace = etw::start(queue.clone(), parent)?;
    let start = now();
    let mut cursor = start;
    let mut lost = 0;
    send(Sample::default())?;
    loop {
        std::thread::sleep(Duration::from_millis(50));
        if stop_requested(&control) {
            break;
        }
        // Allow time for ETW buffers to reach the consumer before sealing a second.
        let until = now() - 2;
        if cursor >= until {
            continue;
        }
        let count = etw::lost()?;
        let mut pending = queue.lock().unwrap();
        pending.lost += count.saturating_sub(lost);
        lost = count;
        let gap = until - cursor > 5;
        if gap {
            cursor = until - 1
        }
        let mut sample = pending.take(cursor);
        drop(pending);
        sample.partial |= cursor == start || gap;
        cursor += 1;
        if send(sample).is_err() {
            break;
        }
    }
    let end = now();
    trace.stop().map_err(|e| format!("ETW shutdown: {e:?}"))?;
    for t in cursor.max(end - 4)..=end {
        let mut sample = queue.lock().unwrap().take(t);
        sample.partial = true;
        send(sample)?;
    }
    Ok(())
}
fn stop_requested(pipe: &std::fs::File) -> bool {
    available_bytes(pipe) != Some(0)
}

fn available_bytes(pipe: &std::fs::File) -> Option<u32> {
    use std::{os::windows::io::AsRawHandle, ptr::null_mut};
    let mut available = 0;
    unsafe {
        windows_sys::Win32::System::Pipes::PeekNamedPipe(
            pipe.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut available,
            null_mut(),
        )
        .ne(&0)
        .then_some(available)
    }
}
// A blocking read on a cloned synchronous Windows pipe can serialize
// writes behind it. Only read bytes already buffered by the sole producer.
struct SampleReader(std::fs::File, Receiver<()>);
impl std::io::Read for SampleReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self
                .1
                .try_recv()
                .is_err_and(|e| e == mpsc::TryRecvError::Disconnected)
            {
                return Ok(0);
            }
            match available_bytes(&self.0) {
                None => return Ok(0),
                Some(0) => std::thread::sleep(Duration::from_millis(20)),
                Some(n) => {
                    let len = buf.len().min(n as usize);
                    return self.0.read(&mut buf[..len]);
                }
            }
        }
    }
}

pub struct Session {
    pub samples: Receiver<Message>,
    _lifetime: SyncSender<()>,
    control: Receiver<std::fs::File>,
    pipe: Option<std::fs::File>,
}
impl Session {
    pub fn command(&mut self, byte: u8) -> Result<()> {
        if self.pipe.is_none() {
            self.pipe = Some(self.control.try_recv()?);
        }
        let pipe = self.pipe.as_mut().unwrap();
        pipe.write_all(&[byte])?;
        Ok(())
    }
}
pub fn start(persistent_approval: bool) -> Session {
    let (lifetime, closed) = mpsc::sync_channel(0);
    let (control, stop) = mpsc::sync_channel(1);
    let (tx, rx) = mpsc::sync_channel(8);
    std::thread::spawn(move || {
        if let Err(err) = read(&tx, control, persistent_approval, closed) {
            let _ = tx.send(Err(err.to_string()));
        }
    });
    Session {
        samples: rx,
        _lifetime: lifetime,
        control: stop,
        pipe: None,
    }
}
fn read(
    tx: &SyncSender<Message>,
    control: SyncSender<std::fs::File>,
    persistent_approval: bool,
    closed: Receiver<()>,
) -> Result<()> {
    let pipe = elevation::launch(persistent_approval)?;
    control.send(pipe.try_clone()?)?;
    let mut missed = 0;
    for line in BufReader::new(SampleReader(pipe, closed)).lines() {
        let mut sample = serde_json::from_str::<Message>(&line?)??;
        // Never discard the handshake or pause acknowledgement under load.
        if sample.t <= 0 {
            sample.lost += missed;
            tx.send(Ok(sample))?;
            missed = 0;
            continue;
        }
        sample.lost += missed;
        sample.partial |= missed > 0;
        match tx.try_send(Ok(sample)) {
            Ok(()) => missed = 0,
            Err(TrySendError::Disconnected(_)) => return Ok(()),
            Err(TrySendError::Full(Ok(s))) => {
                missed = s.lost + s.writes.iter().map(|w| w.count).sum::<u64>()
            }
            _ => unreachable!(),
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn simulated_session() -> (Session, std::io::PipeReader, SyncSender<Message>) {
    let (reader, writer) = std::io::pipe().unwrap();
    let handle: std::os::windows::io::OwnedHandle = writer.into();
    let (tx, samples) = mpsc::sync_channel(8);
    (
        Session {
            samples,
            _lifetime: mpsc::sync_channel(0).0,
            control: mpsc::channel().1,
            pipe: Some(handle.into()),
        },
        reader,
        tx,
    )
}
