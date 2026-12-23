package dev.terraintool.block;

import net.minecraft.core.BlockPos;
import net.minecraft.tags.BlockTags;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.InsideBlockEffectApplier;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.DoublePlantBlock;
import net.minecraft.world.level.block.state.BlockState;

/** A two-block desert plant (ocotillo, chia): on dry ground, and maybe spiny. */
public class DesertDoublePlantBlock extends DoublePlantBlock {
	/** Whether it pricks what walks into it. */
	private final boolean spiny;

	/**
	 * {@code properties}: a plant's, as {@link ModBlocks} makes them (no collision, broken at a
	 * touch). {@code spiny}: it pricks what walks into it.
	 */
	public DesertDoublePlantBlock(Properties properties, boolean spiny) {
		super(properties);
		this.spiny = spiny;
	}

	/** On ground that holds dry vegetation (vanilla's tag) as well as where other plants grow. */
	@Override
	protected boolean mayPlaceOn(BlockState state, BlockGetter level, BlockPos pos) {
		return state.is(BlockTags.SUPPORTS_DRY_VEGETATION) || state.is(BlockTags.SUPPORTS_VEGETATION);
	}

	/** A spiny one pricks living things inside it, with a cactus's damage; dropped items are left alone. */
	@Override
	protected void entityInside(BlockState state, Level level, BlockPos pos, Entity entity, InsideBlockEffectApplier effects, boolean past) {
		if (spiny && entity instanceof LivingEntity) {
			entity.hurt(level.damageSources().cactus(), 1.0F);
		}
	}
}
