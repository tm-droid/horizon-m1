fn m1_handy_dots_seen(bar: &ClientWaypoints, view: &View<'_>) {
    if !m1_handy_dots::begin() {
        return;
    }
    for w in &bar.waypoints {
        // The dots the bar goes on to draw, and only those.
        if let WaypointId::Uuid(player) = w.id
            && player != view.camera_uuid
            && m1_handy_dots::plain_style(&w.style)
            && let Some(left) = m1_handy_dots::left(view.gui_width, view.yaw_angle(w))
        {
            m1_handy_dots::add(m1_handy_dots::Dot {
                player,
                distance_sq: view.distance_sq(w),
                left,
                top: view.gui_height - 31,
            });
        }
    }
}
