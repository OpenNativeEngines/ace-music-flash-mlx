//! File names, byte lengths and object IDs from the Desktop 5f88f6a7 catalog.

use super::File;

pub(super) const FOUR_BIT: &[File] = &[
    File(
        "model.safetensors",
        1096873622,
        "c5386ed0a8bc4a2d5dc6861d1d1088c7c350e69e58c2ae2fc2b191955b683208",
    ),
    File(
        "config.json",
        3094,
        "ae8e3bba7bfb31e748c4e4bea49abd02813f978d",
    ),
];

pub(super) const EIGHT_BIT: &[File] = &[
    File(
        "model.safetensors",
        2070818346,
        "e51284d92d3003272c0e95139ed108e60852ab465df94ccf96734225ef5fc3f3",
    ),
    File(
        "config.json",
        3094,
        "f4ba52432d407872d862c9e97eb1c6f9165ef79e",
    ),
];

pub(super) const LANGUAGE: &[File] = &[
    File(
        "loop/config.json",
        105,
        "d10d3adcb9294f326674211774561e873c45e861",
    ),
    File(
        "loop/weights.safetensors",
        8397032,
        "c89242cc2f040dc5c845f7c200cc2eb699a5158362968727b1d09ee0beb42c75",
    ),
    File(
        "tokenizer.json",
        26084173,
        "180dc437638af067d84fa6fc44cc14a0073785b6451684dd2a0c25115b4814e9",
    ),
];

pub(super) const SHARED: &[File] = &[
    File(
        "drafter/config.json",
        1433,
        "c9eba0c5d4a2430cc8f1b3f53a4b82423e6f6122",
    ),
    File(
        "drafter/model.safetensors",
        3112621250,
        "7e7eb20cabb49896bba6128b68b96dc05a51d9af68e14969dcb048421e135ed9",
    ),
    File(
        "dit/config.json",
        2580,
        "4c90aef41a8641daaf941dd71bc6654818bd0d93",
    ),
    File(
        "dit/tokenizer/tokenizer.json",
        12807982,
        "5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42",
    ),
    File(
        "dit/weights.safetensors",
        5875962576,
        "338b34787ac0dd4b35310de62f6025bd0a1fd4a33e89daf0aa602cc2f1252db9",
    ),
    File(
        "decoder/config.json",
        144,
        "b3663dca2e9ad1a70c56600c5ed70e7507fe1fb7",
    ),
    File(
        "decoder/weights.safetensors",
        724341928,
        "e36eb8810b8eb80ab82de01996c911a3633eeb4b7ddb0c54c7ca469219790d77",
    ),
];
