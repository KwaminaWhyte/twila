#!/bin/sh
# Till's Play Store screenshots, taken on the Android emulator or phone adb
# sees. Start from a fresh install (or clear the app's data) so the cart
# and orders start empty. Run: sh store/screenshots.sh
. "$(dirname "$0")/../../screenshots-lib.sh"

start_app

drive wait "A demo shop"
shot 01-shop

drive tap "Add Stoneware mug"
drive tap "Add Coffee beans"
drive tap "Add Desk plant"
drive tap "Cart"
drive wait "Checkout"
shot 02-cart

drive tap "Checkout"
drive type "Wallet number" "024 412 3456"
shot 03-mobile-money

drive tap "Pay USD 52.00"
drive wait "Your phone's prompt"
shot 04-prompt

drive tap "Ignore it"
drive wait "s left"
shot 05-waiting
drive tap "Cancel payment"

drive tap "Pay USD 52.00"
drive wait "Your phone's prompt"
drive tap "Not enough money"
drive wait "Not enough money in the wallet"
# Let the "Payment cancelled" toast from the cancel above fade first.
sleep 4
shot 06-declined

drive tap "Try again"
drive tap "Pay USD 52.00"
drive wait "Your phone's prompt"
drive tap "Approve"
drive wait "Payment received" 10
shot 07-receipt

drive tap "Done"
drive wait "Orders"
shot 08-orders
