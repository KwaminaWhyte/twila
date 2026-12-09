Let's make a little arcade game called Catch.

- A `GameMenu` screen with the title "Catch", "Best: 0" (the best score so far, saved on the phone) and a "Play" button.
- Play is a real-time game drawn on a canvas, running every frame: a basket near the bottom follows the player's finger left and right, and fruit (plain coloured circles are fine, no image files) falls from random places at the top, a bit faster over time. Each fruit caught scores 1. After 3 missed fruit the game ends.
- The game shows the score while you play.
- Game over opens a `GameOver` screen, given the score, that says "Score: 7", "New best!" when it beats the best (and saves it), a "Play again" button, and a "Menu" button that goes back to the menu.
