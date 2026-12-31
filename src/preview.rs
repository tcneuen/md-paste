//! Preview window: Markdown on the left, the exact HTML md-paste would put on
//! the clipboard on the right, rendered by the system's WebView2.

use winit::{
    dpi::LogicalSize,
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};
use wry::{http::Request, NewWindowResponse, WebContext, WebView, WebViewBuilder};

pub struct Preview {
    // Field order matters: the web view must be dropped before its window.
    webview: WebView,
    _context: WebContext,
    window: Window,
}

impl Preview {
    /// `on_input` receives the Markdown each time it changes.
    pub fn open(
        event_loop: &ActiveEventLoop,
        on_input: impl Fn(String) + 'static,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let window = event_loop.create_window(
            Window::default_attributes()
                .with_title("md-paste preview")
                .with_window_icon(Some(crate::icon::window_icon()))
                .with_inner_size(LogicalSize::new(1000.0, 640.0))
                .with_min_inner_size(LogicalSize::new(480.0, 300.0)),
        )?;
        // Without this, WebView2 creates its data folder next to the exe.
        let data = dirs::data_local_dir().map(|dir| dir.join("md-paste").join("preview"));
        let mut context = WebContext::new(data);
        let webview = WebViewBuilder::new_with_web_context(&mut context)
            .with_html(include_str!("preview.html"))
            .with_devtools(false)
            .with_ipc_handler(move |request: Request<String>| on_input(request.into_body()))
            // Links in the preview are for looking at, not for following.
            .with_navigation_handler(|url| url.starts_with("about:") || url.starts_with("data:"))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .build(&window)?;
        let _ = webview.focus();
        Ok(Self {
            webview,
            _context: context,
            window,
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn bring_to_front(&self) {
        self.window.set_minimized(false);
        self.window.focus_window();
        self.focus();
    }

    pub fn focus(&self) {
        let _ = self.webview.focus();
    }

    pub fn show(&self, markdown: &str) {
        let html = serde_json::Value::from(crate::render::to_html(markdown));
        let _ = self.webview.evaluate_script(&format!("show({html})"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ControlFlow, EventLoop, EventLoopProxy},
        platform::windows::EventLoopBuilderExtWindows,
    };

    struct Harness {
        proxy: EventLoopProxy<String>,
        preview: Option<Preview>,
        deadline: Instant,
        rendered: Option<String>,
    }

    impl ApplicationHandler<String> for Harness {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            let proxy = self.proxy.clone();
            let open = Preview::open(event_loop, move |text| {
                let _ = proxy.send_event(text);
            });
            self.preview = Some(open.unwrap());
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

        fn user_event(&mut self, event_loop: &ActiveEventLoop, message: String) {
            if let Some(html) = message.strip_prefix("RENDERED ") {
                self.rendered = Some(html.to_string());
                self.preview = None;
                return event_loop.exit();
            }
            let preview = self.preview.as_ref().unwrap();
            preview.show(&message);
            preview
                .webview
                .evaluate_script("window.ipc.postMessage('RENDERED ' + result.innerHTML)")
                .unwrap();
        }

        // Types again until the page has loaded and answers.
        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            if Instant::now() > self.deadline {
                return event_loop.exit();
            }
            if let Some(preview) = &self.preview {
                let _ = preview.webview.evaluate_script(
                    "if (window.show) { source.value = '**bold** \"q\" </script>'; \
                     source.dispatchEvent(new Event('input')) }",
                );
            }
            event_loop.set_control_flow(ControlFlow::wait_duration(Duration::from_millis(300)));
        }
    }

    #[test]
    fn typed_markdown_is_rendered() {
        let event_loop = EventLoop::with_user_event()
            .with_any_thread(true)
            .build()
            .unwrap();
        let mut harness = Harness {
            proxy: event_loop.create_proxy(),
            preview: None,
            deadline: Instant::now() + Duration::from_secs(45),
            rendered: None,
        };
        event_loop.run_app(&mut harness).unwrap();
        let html = harness.rendered.expect("the preview never answered");
        assert!(
            html.contains("<strong>bold</strong> \"q\" &lt;/script&gt;"),
            "{html}"
        );
    }
}
