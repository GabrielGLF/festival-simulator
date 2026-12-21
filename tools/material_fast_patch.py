from pathlib import Path
import sys
def patch(s):
    def once(a,b):
        nonlocal s
        if s.count(a)!=1: raise ValueError(f"wrong source at {a[:80]}")
        s=s.replace(a,b)
    once('''    to_prepare: HashSet<MaterialBindGroupIndex>,
    /// A list of free bind group indices.''','''    to_prepare: HashSet<MaterialBindGroupIndex>,
    /// Existing uniform buffers with changed contents, uploaded before rendering.
    to_write: HashSet<MaterialBindGroupIndex>,
    /// A list of free bind group indices.''')
    once('''            to_prepare: HashSet::default(),
            free_indices: vec![],''','''            to_prepare: HashSet::default(),
            to_write: HashSet::default(),
            free_indices: vec![],''')
    once('''        self.to_prepare.remove(&binding_id.group);
        self.free_indices.push(binding_id.group);''','''        self.to_prepare.remove(&binding_id.group);
        self.to_write.remove(&binding_id.group);
        self.free_indices.push(binding_id.group);''')
    once('''            MaterialBindGroupAllocator::NonBindless(_) => {
                // Not applicable.
            }''','''            MaterialBindGroupAllocator::NonBindless(ref mut allocator) => {
                allocator.write_uniform_updates(render_queue);
            }''')
    once('''                        if bind_group_allocator
                            .try_update_data(old_binding, &mut self.bind_group_builder)
                        {''','''                        let updated = match &mut *bind_group_allocator {
                            MaterialBindGroupAllocator::NonBindless(allocator)
                                if cfg!(target_arch = "wasm32") =>
                                allocator.try_reuse_uniforms(old_binding, &self.bind_group_builder, material_layout),
                            allocator => allocator.try_update_data(old_binding, &mut self.bind_group_builder),
                        };
                        if updated {''')
    anchor="""    /// Returns a wrapper around the bind group with the given index.
    fn get(&self, group: MaterialBindGroupIndex)"""
    once(anchor,'''    // Update only fixed-width uniform data; any layout/resource change must
    // invalidate the entire bind group through the existing slow path.
    fn try_reuse_uniforms(
        &mut self,
        id: MaterialBindingId,
        source: &BindGroupBuilder,
        expected_layout: &BindGroupLayoutDescriptor,
    ) -> bool {
        let Some(Some(MaterialNonBindlessAllocatedBindGroup::Prepared {
            bind_group, layout, uniform_buffers,
        })) = self.bind_groups.get_mut(id.group.0 as usize) else {
            return false;
        };
        if layout != expected_layout || bind_group.bindings.len() != source.binding_resources.len() {
            return false;
        }
        let mut data_index = 0;
        for ((prior_index, prior), (next_index, next)) in
            bind_group.bindings.iter().zip(source.binding_resources.iter())
        {
            if prior_index != next_index { return false; }
            let same = match (prior, next) {
                (OwnedBindingResource::Buffer(a), UnpreparedBindingResource::Buffer(b)) => a.id() == b.id(),
                (OwnedBindingResource::ShaderBuffer(a), UnpreparedBindingResource::ShaderBuffer(b)) => a.id() == b.id(),
                (OwnedBindingResource::TextureView(da, a), UnpreparedBindingResource::TextureView(db, b)) =>
                    da == db && a.id() == b.id(),
                (OwnedBindingResource::Sampler(ta, a), UnpreparedBindingResource::Sampler(tb, b)) =>
                    ta == tb && a.id() == b.id(),
                (OwnedBindingResource::Data(prior), UnpreparedBindingResource::Data(range)) => {
                    let bytes = source.data_buffer.get(range.start as usize..range.end as usize);
                    let Some(buf) = uniform_buffers.get(data_index) else { return false; };
                    data_index += 1;
                    bytes.is_some_and(|v| {
                        v.len() == prior.len() && !v.is_empty() && v.len() % 4 == 0
                            && v.len() as u64 <= buf.size() && buf.usage().contains(BufferUsages::COPY_DST)
                    })
                }
                _ => false,
            };
            if !same { return false; }
        }
        if data_index != uniform_buffers.len() { return false; }
        let mut changed = false;
        for ((_, prior), (_, next)) in
            bind_group.bindings.iter_mut().zip(source.binding_resources.iter())
        {
            if let (OwnedBindingResource::Data(prior), UnpreparedBindingResource::Data(range)) =
                (prior, next)
            {
                let bytes = &source.data_buffer[range.start as usize..range.end as usize];
                if prior.0.as_slice() != bytes {
                    prior.0.copy_from_slice(bytes);
                    changed = true;
                }
            }
        }
        if changed { self.to_write.insert(id.group); }
        true
    }

    fn write_uniform_updates(&mut self, queue: &RenderQueue) {
        for ix in self.to_write.drain() {
            let Some(Some(MaterialNonBindlessAllocatedBindGroup::Prepared {
                bind_group, uniform_buffers, ..
            })) = self.bind_groups.get(ix.0 as usize) else { continue; };
            let data = bind_group.bindings.iter().filter_map(|(_, binding)| match binding {
                OwnedBindingResource::Data(bytes) => Some(bytes),
                _ => None,
            });
            for (bytes, buffer) in data.zip(uniform_buffers) {
                queue.write_buffer(buffer, 0, &bytes.0);
            }
        }
    }

'''+anchor)
    return s
if __name__ == "__main__":
    p = Path(sys.argv[1])
    p.write_text(patch(p.read_text(encoding="utf-8")), encoding="utf-8")
