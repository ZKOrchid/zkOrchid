//! Construct an unsigned testnet PCZT against an existing, synchronized wallet.
use zcash_client_backend::{
    data_api::{
        InputSource, WalletCommitmentTrees, WalletRead, WalletWrite,
        wallet::{create_pczt_from_proposal, propose_standard_transfer_to_address},
    },
    fees::StandardFeeRule,
    util::SystemClock,
    wallet::OvkPolicy,
};
use zcash_primitives::transaction::builder::BundlePadding;
use zcash_protocol::{ShieldedPool, consensus::TEST_NETWORK};

/// The caller owns the wallet, randomness, user approval, signing and broadcast.
/// Never expose the returned PCZT as a public receipt. It carries wallet information.
pub fn prepare_testnet<Db>(
    db: &mut Db,
    account: <Db as WalletRead>::AccountId,
    rng: &mut impl rand_core::CryptoRng,
    source: &str,
    recipient: &str,
) -> Result<Vec<u8>, &'static str>
where
    Db: WalletWrite
        + WalletCommitmentTrees
        + InputSource<Error = <Db as WalletRead>::Error, AccountId = <Db as WalletRead>::AccountId>,
    <Db as WalletRead>::AccountId: serde::Serialize + Copy,
    <Db as InputSource>::NoteRef: Copy + Eq + Ord,
{
    let (address, amount) = zkorchid::testnet_payment(source, recipient)?;
    let proposal = propose_standard_transfer_to_address::<_, _, ()>(
        db,
        &TEST_NETWORK,
        StandardFeeRule::Zip317,
        account,
        Default::default(),
        &address,
        amount,
        None,
        None,
        ShieldedPool::Orchard,
        Default::default(),
        None,
        None,
    )
    .map_err(
        |_| "Cannot propose transfer. Check wallet sync, available shielded notes and fees.",
    )?;
    let pczt = create_pczt_from_proposal::<_, _, (), _, (), _>(
        db,
        &TEST_NETWORK,
        &SystemClock,
        rng,
        account,
        OvkPolicy::Sender,
        &proposal,
        None,
        BundlePadding::DEFAULT,
    )
    .map_err(|_| "Wallet could not assemble this proposal into a PCZT.")?;
    pczt.serialize().map_err(|_| "PCZT serialization failed.")
}

#[cfg(test)]
mod tests {
    use super::prepare_testnet;
    use zcash_client_backend::data_api::{
        Account,
        testing::{AddressType, TestBuilder},
    };
    use zcash_client_sqlite::testing::{BlockCache, db::TestDbFactory};
    use zcash_primitives::block::BlockHash;
    use zcash_protocol::{
        consensus::{NetworkUpgrade, Parameters, TEST_NETWORK},
        local_consensus::LocalNetwork,
        value::Zatoshis,
    };

    #[test]
    fn prepares_unsigned_invoice_from_scanned_shielded_notes() {
        let invoice = include_str!("../../../examples/invoice.zko");
        let recipient = "ztestsapling1qqqqqqqqqqqqqqqqqqcguyvaw2vjk4sdyeg0lc970u659lvhqq7t0np6hlup5lusxle75ss7jnk";
        let upgrade = NetworkUpgrade::Nu6;
        let height = TEST_NETWORK.activation_height(upgrade).unwrap();
        let mut state = TestBuilder::new()
            .with_network(LocalNetwork::new(&[(upgrade, height)]).unwrap())
            .with_block_cache(BlockCache::new())
            .with_data_store_factory(TestDbFactory::default())
            .with_account_from_sapling_activation(BlockHash([0; 32]))
            .build();
        let account = state.test_account().unwrap().id();
        let viewing = state.test_account_sapling().unwrap().clone();
        let (first, _, _) = state.generate_next_block(
            &viewing,
            AddressType::DefaultExternal,
            Zatoshis::const_from_u64(50_000_000),
        );
        for _ in 0..10 {
            state.generate_empty_block();
        }
        state.scan_cached_blocks(first, 11);
        let mut rng = rand::rng();
        let db = state.wallet_mut();
        assert!(prepare_testnet(db, account, &mut rng, invoice, "invalid").is_err());
        assert!(
            prepare_testnet(
                db,
                account,
                &mut rng,
                &invoice.replace("0.25", "0.50"),
                recipient
            )
            .is_err()
        );
        let bytes = prepare_testnet(db, account, &mut rng, invoice, recipient).unwrap();
        let pczt = pczt::Pczt::parse(&bytes).unwrap();
        let spends = pczt.sapling().spends();
        assert_eq!(spends.len(), 1);
        assert!(spends[0].spend_auth_sig().is_none());
        assert!(
            pczt.sapling()
                .outputs()
                .iter()
                .any(|output| output.user_address().as_deref() == Some(recipient)
                    && *output.value() == Some(25_000_000))
        );
    }
}
