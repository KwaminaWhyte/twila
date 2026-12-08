#!/bin/sh
# Jotter's Play Store screenshots, taken on the Android emulator or phone
# adb sees. Start from a fresh install (or clear the app's data) so the
# list starts with the welcome note only. Run: sh store/screenshots.sh
. "$(dirname "$0")/../../screenshots-lib.sh"

start_app

note() {
  drive tap "New"
  drive wait "New note"
  drive type "Title" "$1"
  drive type "Start writing" "$2"
  drive back
}

note "Groceries" "Rice, tomatoes, eggs, plantain, milk. Ask about the fresh bread."
note "Wi-Fi at the studio" "Network: Studio-5G. Password is on the fridge."
note "Book ideas" "A detective who solves cases only by reading receipts."
note "Gift list" "Ama: a good pen. Kofi: running socks. Mum: a plant."
drive swipe "Wi-Fi at the studio" "Pin"
shot 01-list

drive tap "Book ideas"
drive wait "words"
shot 02-editor
drive back

drive type "Search" "gift"
drive wait "Gift list"
shot 03-search
drive type "Search" ""

drive swipe "Groceries" "Delete"
drive wait "Undo"
shot 04-swipe-undo
drive tap "Undo"

drive tap "About"
drive wait "Your notes are yours"
shot 05-about
drive back

adb shell cmd uimode night yes >/dev/null
sleep 2
shot 06-dark
