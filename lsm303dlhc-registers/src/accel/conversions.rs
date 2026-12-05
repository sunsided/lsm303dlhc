use crate::accel::{OutXHighA, OutXLowA, OutYHighA, OutYLowA, OutZHighA, OutZLowA};

byte_pair_add!(
    OutXLowA + OutXHighA,
    OutYLowA + OutYHighA,
    OutZLowA + OutZHighA
);
