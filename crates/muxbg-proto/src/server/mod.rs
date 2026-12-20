use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::frame::Render;
use crate::request::Request;
use crate::response::Response;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerEvent {
    Render(Render),
    RequestServed {
        request: Request,
        response: Response,
    },
    CommandApplied(Command),
    ClientDetached,
    ClientAttached {
        session: String,
    },
    SessionEnded,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Size;

    #[test]
    fn render_event_holds_frame() {
        let event = ServerEvent::Render(Render::empty(Size::new(80, 24)));
        match event {
            ServerEvent::Render(render) => assert_eq!(render.size, Size::new(80, 24)),
            _ => panic!("unexpected variant"),
        }
    }
}
