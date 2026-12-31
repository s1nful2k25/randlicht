use super::{power, prepare, publish, run, startup, Result, Screen, Settings, Strip, STOP};
use crate::tray::{self, Action};
use serde_json::json;
use std::{path::PathBuf, sync::atomic::Ordering};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Theme, WindowBuilder},
};
use wry::{WebContext, WebViewBuilder};

enum Message {
    Tray(Action),
    Request(String),
    Report(String),
    Done(Option<String>),
}
#[derive(serde::Deserialize)]
struct Request {
    action: String,
    config: Option<Settings>,
    on: Option<bool>,
    #[serde(default)]
    rev: u64,
}

// Drop the browser before its context. The native window remains the
// message target for tray commands and power notifications.
type Panel = (wry::WebView, WebContext);
fn load_panel(
    window: &tao::window::Window,
    input: tao::event_loop::EventLoopProxy<Message>,
) -> Result<Panel> {
    let html = include_str!("ui.html")
        .replace("/*CSS*/", include_str!("ui.css"))
        .replace("/*APP*/", include_str!("ui.js"));
    let data_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Randlicht")
        .join("WebView");
    let mut context = WebContext::new(Some(data_dir));
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_incognito(true)
        .with_background_color((15, 18, 23, 255))
        .with_html(html)
        .with_navigation_handler({
            let first = std::cell::Cell::new(true);
            move |url| first.replace(false) || url == "about:blank"
        })
        .with_ipc_handler(move |req| {
            let _ = input.send_event(Message::Request(req.into_body()));
        })
        .build(window)?;

    Ok((view, context))
}

pub fn open(path: PathBuf, mut screens: Vec<Screen>, auto: bool) -> Result<()> {
    #[cfg(windows)]
    if super::platform::already_open(auto) {
        return Ok(());
    }

    let loaded = Settings::load(&path)?;
    let saved = loaded.is_some();
    let mut current = loaded.unwrap_or_else(|| Settings {
        strips: (1..=screens.len().min(2))
            .map(|screen| Strip {
                screen,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    let auto = auto && saved;
    if saved && !std::fs::read_to_string(&path)?.contains("\"profiles\"") {
        current.save(&path)?;
    }
    let presets = crate::config::presets();
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let input = proxy.clone();
    let window = WindowBuilder::new()
        .with_title("Randlicht")
        .with_visible(!auto)
        .with_inner_size(LogicalSize::new(1024., 828.))
        .with_min_inner_size(LogicalSize::new(540., 520.))
        .with_theme(Some(Theme::Dark))
        .build(&event_loop)?;
    power::observe(&window)?;
    let menu = proxy.clone();
    let has_icon = tray::install(&window, move |a| {
        let _ = menu.send_event(Message::Tray(a));
    });
    #[cfg(target_os = "macos")]
    let event_loop = {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        let mut event_loop = event_loop;
        if has_icon {
            event_loop.set_activation_policy(ActivationPolicy::Accessory);
            event_loop.set_dock_visibility(false);
        }
        event_loop
    };
    let mut panel = if auto && has_icon {
        None
    } else {
        Some(load_panel(&window, input.clone())?)
    };
    let mut current_mode = "live";
    let start = move |c: Settings, displays: Vec<Screen>, mode: &'static str| -> Result<()> {
        let target = proxy.clone();
        prepare(&c);
        std::thread::Builder::new()
            .name("Randlicht".into())
            .spawn(move || {
                let result = run(&c, &displays, mode, |status| {
                    let _ = target.send_event(Message::Report(status));
                });
                let _ = target.send_event(Message::Done(result.err().map(|e| e.to_string())));
            })?;
        Ok(())
    };
    let mut running = auto;
    let mut closing = false;
    let mut deadline = None;
    let mut persisted = saved;
    let mut last_status = String::new();
    if auto {
        if !has_icon {
            window.set_visible(true);
            window.set_minimized(true);
        }
        start(current.clone(), screens.clone(), "--run")?;
    }
    tray::running(auto);
    event_loop.run(move|event,_,flow|{
        *flow=ControlFlow::Wait;
        if let Some(t)=deadline{
            if std::time::Instant::now()>=t{*flow=ControlFlow::Exit;return;}
            *flow=ControlFlow::WaitUntil(t);
        }

        let emit=|data:serde_json::Value|{if let Some((view,_))=&panel {let _=view.evaluate_script(&format!("window.receive?.({data})"));}};
        let refresh=|dest:&mut Vec<Screen>|{
            if let Ok(mut list)=crate::platform::screens(){
                list.sort_by_key(|s|(s.x,s.y,s.id));
                if !list.is_empty(){*dest=list;}
            }
        };
        match event {
            Event::UserEvent(Message::Tray(Action::Show)) if !closing=>{
                window.set_minimized(false);
                if panel.is_none(){
                    refresh(&mut screens);
                    match load_panel(&window,input.clone()){
                        Ok(new_panel)=>panel=Some(new_panel),
                        Err(e)=>{
                            eprintln!("Randlicht: {e}");
                            #[cfg(windows)]
                            unsafe {
                                use windows::{core::{w,HSTRING},Win32::UI::WindowsAndMessaging::*};
                                let _=MessageBoxW(None,&HSTRING::from(format!("Oberfläche konnte nicht starten. Bitte erneut öffnen.\n{e}")),w!("Randlicht"),MB_ICONERROR);
                            }
                            return;
                        }
                    }
                }
                window.set_visible(true);
                window.set_focus();
            }
            Event::UserEvent(Message::Tray(Action::Toggle)) if !closing=>{
                if running {STOP.store(true,Ordering::Relaxed);}
                else if persisted {
                    refresh(&mut screens);
                    last_status.clear();
                    match start(current.clone(),screens.clone(),"--run"){
                        Ok(())=>{current_mode="live";running=true;tray::running(true);emit(json!({"event":"running"}));}
                        Err(e)=>{let _=input.send_event(Message::Tray(Action::Show));emit(json!({"event":"error","message":e.to_string(),"running":false}));}
                    }
                }else{let _=input.send_event(Message::Tray(Action::Show));}
            }
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}
            | Event::UserEvent(Message::Tray(Action::Hide)) if tray::active() && !closing=>{
                window.set_visible(false);
                drop(panel.take());
            }
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}
            | Event::UserEvent(Message::Tray(Action::Quit))=>{
                STOP.store(true,Ordering::Relaxed);
                if running && !closing{
                    closing=true;window.set_visible(false);
                    let t=std::time::Instant::now()+std::time::Duration::from_secs(3);deadline=Some(t);*flow=ControlFlow::WaitUntil(t);
                }else{*flow=ControlFlow::Exit;}
            }
            Event::UserEvent(Message::Request(raw)) if !closing=>{
                let mut handle=||->Result<()>{
                    let req:Request=serde_json::from_str(&raw)?;
                    match req.action.as_str(){
                        "init"=>{
                            emit(json!({"event":"init","config":current,"screens":screens,"saved":persisted,"path":path,"defaults":presets,"autostart":startup::enabled().unwrap_or(false)}));
                            if running {
                                emit(json!({"event":"running","mode":current_mode}));
                                if !last_status.is_empty(){emit(json!({"event":"status","message":last_status}));}
                            }
                            return Ok(());
                        }
                        "startup"=>{
                            let on=req.on.ok_or("Autostart-Wert fehlt")?;
                            let result=startup::set(on);
                            emit(json!({"event":"startup","on":startup::enabled().unwrap_or(false)}));
                            return result;
                        }
                        "stop"=>{STOP.store(true,Ordering::Relaxed);return Ok(());}
                        "save"|"live"|"test"|"bench"=>(),
                        _=>return Err("Unbekannte Aktion".into())
                    }
                    let mut c=req.config.ok_or("Einstellungen fehlen.")?;
                    c.validate()?;
                    c.remember_levels();
                    if !persisted || c!=current {
                        c.save(&path)?;
                        persisted=true;
                        current=c.clone();
                    }
                    emit(json!({"event":"saved","rev":req.rev}));
                    if req.action=="save" {publish(&c);return Ok(());}
                    if running{return Err("Bitte zuerst die laufende Ausgabe stoppen.".into());}
                    let mode=match req.action.as_str(){"test"=>"--test","bench"=>"--bench",_=>"--run"};
                    refresh(&mut screens);
                    if mode!="--test" && c.strips.iter().any(|s|s.screen>screens.len()){
                        return Err("Ein Monitor fehlt. Bitte die Zuordnung prüfen.".into());
                    }
                    last_status.clear();
                    start(c,screens.clone(),mode)?;
                    current_mode=mode.trim_start_matches("--");
                    if current_mode=="run"{current_mode="live";}
                    running=true;
                    tray::running(true);
                    Ok(())
                };
                if let Err(e)=handle(){emit(json!({"event":"error","message":e.to_string(),"running":running}));}
            }
            Event::UserEvent(Message::Report(status))=>{
                if status=="active"{refresh(&mut screens);}
                emit(json!({"event":"status","message":status,"screens":screens}));
                last_status=status;
            }
            Event::UserEvent(Message::Done(err))=>{
                running=false;
                tray::running(false);
                if closing{*flow=ControlFlow::Exit;}
                else{emit(json!({"event":"done","message":err}));}
            }
            _=>()
        }
    })
}
