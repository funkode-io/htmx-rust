pub fn answered<Answered>(request_answered: impl Future<Output = Answered>) -> Answered {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(request_answered)
}
