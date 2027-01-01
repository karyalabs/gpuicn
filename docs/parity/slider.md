# Slider parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/slider/slider.rs`, using GPUI Kit 0.6.4.

Slider takes a retained Kit SliderState configured with range, step and initial value. Kit owns pointer and keyboard changes, on both axes and for ranges; gpuicn supplies the Nova track, range and thumb styles. `Slider::gradient` paints the whole track with color stops instead of the filled range, for color sliders such as the Color Picker's.

A value that is a pair, such as `default_value((20., 80.))`, draws a thumb at
each end, as shadcn's slider does for an array of two. Kit's keys move only a
range's last thumb, so gpuicn gives the first one its own focus, keys and slider
role (`start_aria_label` names it); Tab reaches the lower value first. More
than two thumbs are not supported. `Slider::vertical` stands the slider up. The
whole 20px height of the row takes a press, not only the 4px line.
