# Look organizer

A window to change your look, like the one of the client, with your clothes in order.

| | |
|---|---|
| `:clothes`, `:ropa`, or its icon in the bottom bar | opens it |
| The bar over the clothes | shows only the starred, the ordinary, the HC, the claimed, the rare and limited, or the NFT ones |
| The star of a garment | keeps it with your favourites |
| The magnifier | looks for a garment by its name |
| The box beside it | shows also the clothes you do not have, to try them on |
| The edge under the clothes | makes the window taller, with more rows |

- Under the avatar it says the name and the kind of what you wear in that part.
- It has the featured looks, your effects and your NFT looks too, and the effect is seen on the avatar.
- When you change to a garment without colours and back, your colours come back.
- Nothing changes in the hotel until you press Save changes.
- The hotel tells the claimed clothes only when you enter. If you install it inside of the hotel, an alert asks you to enter again, once.
- Clothes you do not have, and clothes or colours of HC without it, can only be tried on. The button to save is off while you wear
  one, and it says why.

## Where its data comes from

- **The kind and the name of a garment.** The client tells them, from the furni that gives it, so new clothes are known without a new
  version. `data/exceptions.txt` has the few furni whose code does not say what they are.
- **Where the avatar stands.** `data/boxes.bin` has the box of each garment in its eight directions, measured from the clothes of
  Habbo. It only centres the avatar. A garment that is not there is worn just the same.

The pictures of the tabs, the hat of the icon and the marks of HC, rare, limited and NFT come from the Habbo client. The rest was
made for this plugin.
