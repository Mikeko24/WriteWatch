fn main() {
    embed_resource::compile("assets/diskscope.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
