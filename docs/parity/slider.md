# Slider parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/slider/slider.rs`, using GPUI Kit 0.6.4.

Slider takes a retained Kit SliderState configured with range, step and initial value. Kit owns pointer and keyboard changes, including range thumbs; gpuicn supplies the Nova track, range and thumb styles. `Slider::gradient` paints the whole track with color stops instead of the filled range, for color sliders such as the Color Picker's.
