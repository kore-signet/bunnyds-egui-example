use std::{
    cell::RefCell,
    sync::Arc,
    time::{Duration, Instant},
};

use bunnyds::{
    executor::{self, Executor},
    net::AsyncTcpSocket,
    reactor::Reactor,
    sync::DSMutex,
};
use ctru::prelude::*;
use ds_ipc::DSResult;
use egui::Modifiers;
use egui_citro3d::EguiRenderer;



async fn async_main() -> DSResult<()> {
    // let
    // let lopubg_addr = if self.log_to_3dslink && unsafe { ctru_sys::__3dslink_host.s_addr } != 0 { Some (
    //     SocketAddrV4::new(Ipv4Addr::from_bits(unsafe { ctru_sys::__3dslink_host }.s_addr.to_be()), 17491)
    // )} else { self.log_to_address };

    // let log_task = if let Some(log_addr) = log_addr {
    //     let (writer_tx, writer_task) = dslink::connect_dslink(log_addr);
    //     tracing_subscriber::fmt().without_time().with_writer(writer_tx).init();
    //     Some(writer_task)
    // } else {
    //     None
    // };
    let key_mapping = [
        (KeyPad::DPAD_UP, (egui::Key::ArrowUp, Modifiers::default())),
        (
            KeyPad::DPAD_DOWN,
            (egui::Key::ArrowDown, Modifiers::default()),
        ),
        (
            KeyPad::DPAD_LEFT,
            (egui::Key::ArrowLeft, Modifiers::default()),
        ),
        (
            KeyPad::DPAD_RIGHT,
            (egui::Key::ArrowRight, Modifiers::default()),
        ),
        (KeyPad::R, (egui::Key::Tab, Modifiers::default())),
        (KeyPad::L, (egui::Key::Tab, Modifiers::SHIFT)),
        (KeyPad::A, (egui::Key::Enter, Modifiers::default())),
        (KeyPad::B, (egui::Key::Escape, Modifiers::default())),
    ];

    let server = AsyncTcpSocket::bind("0.0.0.0:3027")?;
    let client = server.accept().await?;

    let messages: Arc<DSMutex<Vec<String>>> = Arc::new(DSMutex::new(Vec::new()));
    let messages_tx: Arc<DSMutex<Vec<String>>> = Arc::clone(&messages);

    let message_task = executor::spawn(async move {
        let mut rd_buf = [0u8; 1024];
        while let Ok(bytes_read) = client.recv(&mut rd_buf).await {
            if bytes_read == 0 {
                return;
            }

            messages_tx
                .lock()
                .await
                .push(String::from_utf8_lossy(&rd_buf[..bytes_read]).into());
        }
    });

    let ui_task = executor::spawn_blocking(Some(0x18), Some(2), move || {
        let mut hid = Hid::new().unwrap();
        let apt = Apt::new().unwrap();
        let gfx = Gfx::new().unwrap();
        let mut egui_ctx = EguiRenderer::new(&mut hid, &gfx, &apt, &key_mapping);
        let last_render = RefCell::new(Duration::from_secs(0));
        while apt.main_loop() {
            gfx.wait_for_vblank();
            let render_start = Instant::now();
            egui_ctx.render_frame(
                |ui| {
                    egui::CentralPanel::default().show_inside(ui, |ui| {
                        ui.heading(format!("frame took {:?}", last_render.borrow()));
                        let messages = messages.lock_sync();
                        for message in messages.iter() {
                            ui.label(message.trim());
                        }
                    });
                },
                |_ui| {},
            );
            *last_render.borrow_mut() = render_start.elapsed();
        }
    });

    futures::future::join(ui_task, message_task).await;

    Ok(())
}

fn main() {
    let mut apt = Apt::new().unwrap();
    apt.set_app_cpu_time_limit(30).unwrap();

    let runtime = bunnyds::RuntimeConfiguration {
        fs_workers: 2,
        enable_soc: true,
    }
    .run();

    if let Err(e) = runtime.block_on(async_main()) {
        println!("{e}");
    }

    while apt.main_loop() {
        std::thread::sleep(Duration::from_secs(5));
    }
}
