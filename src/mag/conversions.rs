use crate::mag::{OutXHighM, OutXLowM, OutYHighM, OutYLowM, OutZHighM, OutZLowM};

byte_pair_add!(
    OutXLowM + OutXHighM,
    OutYLowM + OutYHighM,
    OutZLowM + OutZHighM
);
