use super::{aggregation::Pending, process, volumes};
use ferrisetw::{
    EventRecord,
    parser::{Parser, Pointer},
    provider::{Provider, kernel_providers::*},
    schema_locator::SchemaLocator,
    trace::*,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
pub type Queue = Arc<Mutex<Pending>>;
const SESSION: &str = "WriteWatchRust.FileWrites.v1";
pub fn start(queue: Queue, parent: u32) -> Result<KernelTrace, String> {
    let devices = volumes::devices();
    let mut names = HashMap::<usize, String>::new();
    let processes = Arc::new(Mutex::new(HashMap::<u32, String>::new()));
    let cache = processes.clone();
    let lifecycle = move |event: &EventRecord, locator: &SchemaLocator| {
        if !matches!(event.opcode(), 1..=4) {
            return;
        }
        if let Ok(schema) = locator.event_schema(event)
            && let Ok(pid) = Parser::create(event, &schema).try_parse::<u32>("ProcessId")
        {
            cache.lock().unwrap().remove(&pid);
        }
    };
    let file_event = move |r: &EventRecord, l: &SchemaLocator| {
        let op = r.opcode();
        let pid = r.process_id();
        if !matches!(op, 0 | 32 | 35 | 36 | 64 | 66 | 68)
            || (op == 68 && (pid == parent || pid == std::process::id()))
        {
            return;
        }
        let Ok(schema) = l.event_schema(r) else {
            if op == 68 {
                queue.lock().unwrap().lost += 1
            }
            return;
        };
        let parser = Parser::create(r, &schema);
        let Ok(obj) = parser.try_parse::<Pointer>("FileObject") else {
            if op == 68 {
                queue.lock().unwrap().lost += 1
            }
            return;
        };
        let id = *obj;
        match op {
            35 | 66 => {
                names.remove(&id);
            }
            68 => {
                let Ok(size) = parser.try_parse::<u32>("IoSize") else {
                    queue.lock().unwrap().lost += 1;
                    return;
                };
                if size == 0 {
                    return;
                }
                let path = names
                    .get(&id)
                    .or_else(|| {
                        parser
                            .try_parse::<Pointer>("FileKey")
                            .ok()
                            .and_then(|key| names.get(&*key))
                    })
                    .cloned()
                    .unwrap_or_default();
                // Exclude cache manager paging writes, which can repeat a buffered application write.
                if parser
                    .try_parse::<u32>("IoFlags")
                    .is_ok_and(|flags| flags & 2 != 0)
                {
                    return;
                }
                let mut apps = processes.lock().unwrap();
                if apps.len() > 8192 {
                    apps.clear()
                }
                let app = apps
                    .entry(pid)
                    .or_insert_with(|| process::name(pid))
                    .clone();
                queue.lock().unwrap().record(
                    r.raw_timestamp() / 10_000_000 - 11_644_473_600,
                    pid,
                    app,
                    path,
                    size.into(),
                );
            }
            _ => {
                if let Ok(name) =
                    parser.try_parse::<String>(if op == 64 { "OpenPath" } else { "FileName" })
                {
                    if names.len() >= 65536 {
                        names.clear()
                    }
                    names.insert(id, volumes::resolve(name, &devices));
                }
            }
        }
    };
    KernelTrace::new()
        .named(SESSION.to_string())
        .enable(
            Provider::kernel(&PROCESS_PROVIDER)
                .add_callback(lifecycle)
                .build(),
        )
        .enable(
            Provider::kernel(&FILE_IO_PROVIDER)
                .add_callback(file_event)
                .build(),
        )
        .enable(Provider::kernel(&FILE_INIT_IO_PROVIDER).build())
        .enable(Provider::kernel(&DISK_FILE_IO_PROVIDER).build())
        .start_and_process()
        .map_err(|e| format!("Cannot start ETW. Check permissions and active traces. {e:?}"))
}
pub fn lost() -> Result<u64, String> {
    use windows_sys::Win32::System::Diagnostics::Etw::*;
    // ControlTrace needs space after the aligned header for both UTF-16 names.
    let mut buffer = [0u64; 1024];
    let name = crate::system::wide(SESSION);
    unsafe {
        let p = buffer.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
        (*p).Wnode.BufferSize = std::mem::size_of_val(&buffer) as u32;
        (*p).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        (*p).LogFileNameOffset = 4096;
        let code = ControlTraceW(
            std::mem::zeroed(),
            name.as_ptr(),
            p,
            EVENT_TRACE_CONTROL_QUERY,
        );
        if code != 0 {
            return Err(format!(
                "ETW session query failed ({code}). Restart monitoring."
            ));
        }
        Ok((*p).EventsLost as u64 + (*p).RealTimeBuffersLost as u64)
    }
}
