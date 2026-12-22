# Notes

## Pin and Person (22 December 2026)

After `SPI_SETCURSORS`, Windows 11 (22631) shows the new cursors for 15 roles at once, but `LoadCursor` still gives Windows' own
drawing for `Pin` (32671) and `Person` (32672), with every pack tried and with correct paths in the registry. Whether signing out
and in again loads them was not tested. Both are rare variants of the hand, so this does not hold up version 1.
