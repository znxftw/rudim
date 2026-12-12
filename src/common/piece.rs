use std::ops::{Index, IndexMut};

use crate::common::side::Side;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PieceMap<T>(pub [T; 6]);

impl<T> PieceMap<T> {
    #[inline(always)]
    pub const fn new(init: T) -> Self
    where
        T: Copy,
    {
        Self([init; 6])
    }
}

impl<T> Index<Piece> for PieceMap<T> {
    type Output = T;

    #[inline(always)]
    fn index(&self, index: Piece) -> &Self::Output {
        match index {
            Piece::None => panic!("Cannot index PieceMap with Piece::None"),
            _ => &self.0[index as usize],
        }
    }
}

impl<T> IndexMut<Piece> for PieceMap<T> {
    #[inline(always)]
    fn index_mut(&mut self, index: Piece) -> &mut Self::Output {
        match index {
            Piece::None => panic!("Cannot index PieceMap with Piece::None"),
            _ => &mut self.0[index as usize],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Piece {
    Pawn = 0,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
    None,
}

impl Piece {
    pub const ALL_PIECES: usize = 6;

    pub const ALL: [Piece; 6] = [
        Piece::Pawn,
        Piece::Knight,
        Piece::Bishop,
        Piece::Rook,
        Piece::Queen,
        Piece::King,
    ];
}

impl From<usize> for Piece {
    fn from(value: usize) -> Self {
        match value {
            0 => Piece::Pawn,
            1 => Piece::Knight,
            2 => Piece::Bishop,
            3 => Piece::Rook,
            4 => Piece::Queen,
            5 => Piece::King,
            6 => Piece::None,
            _ => panic!("Invalid piece index: {}", value),
        }
    }
}

impl From<Piece> for usize {
    fn from(p: Piece) -> Self {
        p as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ColoredPiece {
    WhitePawn = 0,
    WhiteKnight = 1,
    WhiteBishop = 2,
    WhiteRook = 3,
    WhiteQueen = 4,
    WhiteKing = 5,
    BlackPawn = 6,
    BlackKnight = 7,
    BlackBishop = 8,
    BlackRook = 9,
    BlackQueen = 10,
    BlackKing = 11,
    None = 12,
}

const TO_COLORED: [[ColoredPiece; 7]; 2] = [
    [
        ColoredPiece::WhitePawn,
        ColoredPiece::WhiteKnight,
        ColoredPiece::WhiteBishop,
        ColoredPiece::WhiteRook,
        ColoredPiece::WhiteQueen,
        ColoredPiece::WhiteKing,
        ColoredPiece::None,
    ],
    [
        ColoredPiece::BlackPawn,
        ColoredPiece::BlackKnight,
        ColoredPiece::BlackBishop,
        ColoredPiece::BlackRook,
        ColoredPiece::BlackQueen,
        ColoredPiece::BlackKing,
        ColoredPiece::None,
    ],
];

impl ColoredPiece {
    #[inline(always)]
    pub const fn new(side: Side, piece: Piece) -> Self {
        match side {
            Side::White | Side::Black => TO_COLORED[side as usize][piece as usize],
            Side::Both => Self::None,
        }
    }

    #[inline(always)]
    pub const fn piece(self) -> Piece {
        match self {
            Self::WhitePawn | Self::BlackPawn => Piece::Pawn,
            Self::WhiteKnight | Self::BlackKnight => Piece::Knight,
            Self::WhiteBishop | Self::BlackBishop => Piece::Bishop,
            Self::WhiteRook | Self::BlackRook => Piece::Rook,
            Self::WhiteQueen | Self::BlackQueen => Piece::Queen,
            Self::WhiteKing | Self::BlackKing => Piece::King,
            Self::None => Piece::None,
        }
    }

    #[inline(always)]
    pub const fn side(self) -> Side {
        match self {
            Self::WhitePawn
            | Self::WhiteKnight
            | Self::WhiteBishop
            | Self::WhiteRook
            | Self::WhiteQueen
            | Self::WhiteKing => Side::White,
            Self::BlackPawn
            | Self::BlackKnight
            | Self::BlackBishop
            | Self::BlackRook
            | Self::BlackQueen
            | Self::BlackKing => Side::Black,
            Self::None => Side::Both,
        }
    }

    #[inline(always)]
    pub const fn is_none(self) -> bool {
        matches!(self, Self::None)
    }

    #[inline(always)]
    pub const fn is_some(self) -> bool {
        !matches!(self, Self::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_piece_from_usize() {
        assert_eq!(Piece::from(0), Piece::Pawn);
        assert_eq!(Piece::from(5), Piece::King);
        assert_eq!(Piece::from(6), Piece::None);
    }

    #[test]
    #[should_panic(expected = "Invalid piece index: 7")]
    fn test_piece_from_usize_panics_on_invalid() {
        let _ = Piece::from(7);
    }

    #[test]
    fn test_piece_into_usize() {
        assert_eq!(usize::from(Piece::Pawn), 0);
        assert_eq!(usize::from(Piece::King), 5);
        assert_eq!(usize::from(Piece::None), 6);
    }

    #[test]
    fn test_colored_piece_roundtrip_and_size() {
        assert_eq!(std::mem::size_of::<ColoredPiece>(), 1);
        assert_eq!(std::mem::size_of::<[ColoredPiece; 64]>(), 64);

        for (s_idx, side) in [Side::White, Side::Black].iter().copied().enumerate() {
            for (p_idx, piece) in Piece::ALL.iter().copied().enumerate() {
                let cp = ColoredPiece::new(side, piece);
                assert_eq!(cp.side(), side);
                assert_eq!(cp.piece(), piece);
                assert_eq!(cp as usize, s_idx * 6 + p_idx);
                assert!(cp.is_some());
                assert!(!cp.is_none());
            }
        }

        assert_eq!(
            ColoredPiece::new(Side::White, Piece::None),
            ColoredPiece::None
        );
        assert_eq!(
            ColoredPiece::new(Side::Black, Piece::None),
            ColoredPiece::None
        );
        assert_eq!(
            ColoredPiece::new(Side::Both, Piece::Pawn),
            ColoredPiece::None
        );
        assert_eq!(ColoredPiece::None.piece(), Piece::None);
        assert_eq!(ColoredPiece::None.side(), Side::Both);
        assert!(ColoredPiece::None.is_none());
        assert!(!ColoredPiece::None.is_some());
    }
}
