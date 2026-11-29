//! What a frame does besides drawing (M27.6): the prologue that applies the theme, carries the
//! scroll and keeps the selection in one set of files, and the pumps that collect what the
//! background passes finished. A press never reaches the database through these — they only read
//! the channels and set the status line.

mod pump;
