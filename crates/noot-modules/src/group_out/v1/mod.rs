use noot_module_api::*;

/// The way out of a group: what comes in goes out as it is.
pub struct GroupOut;

impl Module for GroupOut {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.group-out", "Group out").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]);
    const HELP: Help = Help::new(
        "The output of a group: the connector on the right side of its frame. Link the modules of the group to it, \
         and link it to what is outside the group. Every group has one, and it goes when the group does.",
        &[],
    );

    const LISTING: Listing = Listing::new(group::OUTPUT);

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        output[..2 * p.frames].copy_from_slice(&input[..2 * p.frames]);
    }
}
