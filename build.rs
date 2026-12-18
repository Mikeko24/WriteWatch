fn main() {
    embed_resource::compile("assets/writewatch.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
