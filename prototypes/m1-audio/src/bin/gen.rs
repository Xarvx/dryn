// SPDX-License-Identifier: Zlib

//! Writes `test.wav` (10 s tone) and `silent.mp3` (5 s of silent frames) in the current folder.

fn main() {
    m1_audio::write_test_wav(std::path::Path::new("test.wav"), 10, 44_100, 440.0).expect("wav");
    m1_audio::write_silent_mp3(std::path::Path::new("silent.mp3"), 192).expect("mp3");
}
