from pathlib import Path
import sys

def patch(src):
    key = "impl MaterialBindGroupAllocator {"
    assert src.count(key) == 1
    return src.replace(key,key+'''
    /// Experimental browser path: update one already-bound POD uniform without
    /// changing the material resources, layout, binding ID or pipeline key.
    /// Caller must use the material's normal shader-uniform serialization.
    pub fn queue_existing_uniform_data(
        &mut self, id: MaterialBindingId, binding: u32, bytes: &[u8],
    ) -> bool {
        let Self::NonBindless(allocator) = self else { return false; };
        let Some(Some(MaterialNonBindlessAllocatedBindGroup::Prepared {
            bind_group, uniform_buffers, ..
        })) = allocator.bind_groups.get_mut(id.group.0 as usize) else { return false; };
        let mut uniform_data = bind_group.bindings.iter_mut().filter_map(|(index, resource)| {
            match resource {
                OwnedBindingResource::Data(data) => Some((*index, data)),
                _ => None,
            }
        }).zip(uniform_buffers.iter());
        let Some(((_, old), buffer)) = uniform_data.find(|((index, _), _)| *index == binding)
            else { return false; };
        if old.len() != bytes.len() || bytes.is_empty() || bytes.len() % 4 != 0 ||
            bytes.len() as u64 > buffer.size() || !buffer.usage().contains(BufferUsages::COPY_DST)
        {
            return false;
        }
        if old.0.as_slice() != bytes {
            old.0.copy_from_slice(bytes);
            allocator.to_write.insert(id.group);
        }
        true
    }
''')
if __name__ == "__main__":
    p = Path(sys.argv[1])
    p.write_text(patch(p.read_text(encoding="utf-8")), encoding="utf-8")
